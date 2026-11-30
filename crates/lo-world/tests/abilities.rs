//! The map aliens' abilities: summons (on hit, at an HP threshold, on death), the threshold kamikaze and the
//! low-HP flight, on `MapState` alone.

use lo_core::{EntityId, PlayerId};
use lo_world::alien::AlienKind;
use lo_world::msg::SessionMsg;
use lo_world::state::MapState;
use lo_world::{Pos, Weapon};
use serde_json::json;

fn ship(player: PlayerId, x: f64) -> lo_world::ShipSnapshot {
    lo_world::ShipSnapshot {
        player,
        name: "p".into(),
        map: 1,
        pos: Pos::new(x, 0.0),
        speed: 300.0,
        hp: 1000,
        shield: 0,
        faction: 0,
    }
}

fn kind(tip: &str, hp: i64, abilities: serde_json::Value) -> AlienKind {
    AlienKind {
        name: tip.to_string(),
        hp,
        speed: 100.0,
        damage: 0,
        range: 550.0,
        period: 1.0,
        abilities,
        tip: tip.to_string(),
        ..AlienKind::default()
    }
}

fn state(kinds: Vec<(&str, AlienKind)>, low_hp: serde_json::Value) -> MapState {
    let mut m = MapState::new(1);
    m.configure(1800.0, 250.0, 1000.0, 1150.0);
    m.set_kinds(
        kinds.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        low_hp,
        (21000.0, 13100.0),
    );
    m
}

fn weapon(damage: i64) -> Weapon {
    Weapon {
        damage,
        range: 2000.0,
        cooldown: 0.0,
        attack_type: 1,
    }
}

fn packets(rx: &mut tokio::sync::mpsc::UnboundedReceiver<SessionMsg>) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(m) = rx.try_recv() {
        if let SessionMsg::Packets(ps) = m {
            out.extend(ps.into_iter().map(|p| p.class.to_string()));
        }
    }
    out
}

#[test]
fn a_hit_summons_the_helpers() {
    let helper = kind("helper", 10, json!({}));
    let summoner = kind(
        "summoner",
        1000,
        json!({"summon_on_hit": {"type": "helper", "count": 2, "max_count": 4, "cooldown_sec": 10}}),
    );
    let mut m = state(vec![("helper", helper), ("summoner", summoner)], json!({}));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    m.join(ship(PlayerId(1), 0.0), tx);
    let id = m.spawn_alien(
        kind(
            "summoner",
            1000,
            json!({"summon_on_hit": {"type": "helper", "count": 2, "max_count": 4, "cooldown_sec": 10}}),
        ),
        Pos::new(500.0, 0.0),
    );
    assert!(matches!(
        m.attack(PlayerId(1), id, &weapon(10), 1.0),
        lo_world::AttackResult::Hit { .. }
    ));
    m.step(1.1);
    // The summoner plus its two helpers (the third hit would be capped by max_count).
    assert_eq!(m.alien_count(), 3);
}

#[test]
fn the_hp_threshold_summons_once() {
    let helper = kind("helper", 10, json!({}));
    let summoner = kind(
        "threshold",
        100,
        json!({"summon_at_hp_threshold": [{"ratio": 0.5, "type": "helper", "count": 2}]}),
    );
    let mut m = state(vec![("helper", helper), ("summoner", summoner)], json!({}));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    m.join(ship(PlayerId(1), 0.0), tx);
    let id = m.spawn_alien(
        kind(
            "threshold",
            100,
            json!({"summon_at_hp_threshold": [{"ratio": 0.5, "type": "helper", "count": 2}]}),
        ),
        Pos::new(500.0, 0.0),
    );
    // Above the ratio: nothing.
    m.attack(PlayerId(1), id, &weapon(10), 1.0);
    m.step(1.1);
    assert_eq!(m.alien_count(), 1);
    // Below it: two helpers, only once.
    assert_eq!(m.alien_hp(id), Some(90));
    m.attack(PlayerId(1), id, &weapon(40), 2.0);
    m.step(2.1);
    assert_eq!(m.alien_count(), 3);
    m.attack(PlayerId(1), id, &weapon(1), 3.0);
    m.step(3.1);
    assert_eq!(m.alien_count(), 3);
}

#[test]
fn death_spawns_its_helpers() {
    let helper = kind("helper", 10, json!({}));
    let boss = kind(
        "boss",
        100,
        json!({"spawn_on_death": [{"type": "helper", "count": 2}]}),
    );
    let mut m = state(vec![("helper", helper), ("boss", boss)], json!({}));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    m.join(ship(PlayerId(1), 0.0), tx);
    let id = m.spawn_alien(
        kind(
            "boss",
            100,
            json!({"spawn_on_death": [{"type": "helper", "count": 2}]}),
        ),
        Pos::new(500.0, 0.0),
    );
    assert!(matches!(
        m.attack(PlayerId(1), id, &weapon(200), 1.0),
        lo_world::AttackResult::Killed { .. }
    ));
    assert_eq!(m.alien_count(), 2);
}

#[test]
fn the_kamikaze_explodes_at_the_threshold() {
    let barracuda = kind(
        "barracuda",
        100,
        json!({"kamikaze_threshold": {"ratio": 0.5, "wait_sec": 0.0, "approach_sec": 5.0, "radius": 500.0, "damage_hp_ratio": 0.1}}),
    );
    let mut m = state(vec![("barracuda", barracuda)], json!({}));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    m.join(ship(PlayerId(1), 0.0), tx);
    let id = m.spawn_alien(
        kind(
            "barracuda",
            100,
            json!({"kamikaze_threshold": {"ratio": 0.5, "wait_sec": 0.0, "approach_sec": 5.0, "radius": 500.0, "damage_hp_ratio": 0.1}}),
        ),
        Pos::new(100.0, 0.0),
    );
    let _ = m.attack(PlayerId(1), id, &weapon(60), 1.0);
    m.step(2.0);
    let classes = packets(&mut rx);
    assert!(
        classes.contains(&"AttackHitCommand".to_string()),
        "{classes:?}"
    );
    assert!(classes.iter().any(|c| c == "ShipDestroyedCommand"));
    assert_eq!(m.alien_count(), 0);
}

#[test]
fn a_low_hp_alien_flees_and_repairs() {
    let low = json!({"ratio": 0.5, "return_ratio": 0.9,
                     "regeneration": {"hp_ratio_per_sec": 0.1, "cooldown_sec": 0.0}});
    let strauner = kind("streuner", 100, json!({}));
    let mut m = state(vec![("streuner", strauner)], low);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    m.join(ship(PlayerId(1), 0.0), tx);
    let id = m.spawn_alien(kind("streuner", 100, json!({})), Pos::new(500.0, 0.0));
    let _ = m.attack(PlayerId(1), id, &weapon(60), 1.0);
    m.step(1.5);
    let classes = packets(&mut rx);
    assert!(classes.contains(&"MoveCommand".to_string()), "{classes:?}");
    // It runs to the corner; once it parks it repairs.
    m.step(200.0);
    m.step(201.0);
    assert!(m.alien_hp(id).unwrap_or(0) >= 40);
    assert_eq!(m.alien_count(), 1);
    let _ = EntityId(0);
}
