//! The loot boxes against OpenOrbit's `loot.py` (`tests/fixtures/loot.json`, written by
//! `tools/loot_diff/gen_fixture.py`): the spawning boxes, the unique rewards and the reward draws with the same seeds.

use lo_core::GameData;
use lo_core::pyrandom::Random;
use lo_core::settings::Settings;
use lo_game::event_calendar::EventCalendar;
use lo_game::loot::Loot;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn profile(d: Value) -> Profile {
    Profile::from_value("test.json", d)
}

fn pairs(v: &[(String, i64)]) -> Value {
    Value::Array(v.iter().map(|(l, n)| json!([l, n])).collect())
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let cal = EventCalendar::load(&data, Arc::new(Settings::unbound())).unwrap();
    let loot = Loot::load(&data).expect("loot");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/loot.json"))
            .expect("fixture"),
    )
    .expect("json");
    let now = fx["now"].as_f64().unwrap();
    for (kind, expected) in fx["active"].as_object().unwrap() {
        assert_eq!(
            loot.active(kind, &cal, now),
            expected.as_bool().unwrap(),
            "active {kind}"
        );
    }
    for (map, expected) in fx["spawns"].as_object().unwrap() {
        let mut got = loot.spawns(map, &cal, now);
        got.sort();
        let mut want: Vec<(String, i64)> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r[0].as_str().unwrap().to_string(), r[1].as_i64().unwrap()))
            .collect();
        want.sort();
        assert_eq!(got, want, "spawns {map}");
    }
    for c in fx["delay"].as_array().unwrap() {
        let mut rng = Random::new(c["seed"].as_i64().unwrap());
        let got = loot.respawn_delay(c["kind"].as_str().unwrap(), &mut rng);
        let want = c["expected"].as_f64().unwrap();
        assert!((got - want).abs() < 1e-9, "delay {got} != {want}");
    }
    let empty = profile(json!({"ships": {}, "drones": [], "items": {}, "other_items": {}}));
    let own = profile(json!({
        "ships": {"1": {"lootId": "ship_liberator", "designs": ["ship_design_liberator"]}},
        "drones": [{"lootId": "drone_flax"}], "items": {"1": "ship_liberator"},
        "other_items": {"ship_design_liberator": 1, "drone_flax": 2, "resource_booty-key": 5}
    }));
    for c in fx["owned"].as_array().unwrap() {
        let l = c["loot"].as_str().unwrap();
        assert_eq!(
            loot.owned(&empty, l),
            c["empty"].as_bool().unwrap(),
            "owned empty {l}"
        );
        assert_eq!(
            loot.owned(&own, l),
            c["own"].as_bool().unwrap(),
            "owned own {l}"
        );
        assert_eq!(loot.unique(l), c["unique"].as_bool().unwrap(), "unique {l}");
    }
    for c in fx["picks"].as_array().unwrap() {
        let kind = c["kind"].as_str().unwrap();
        let seed = c["seed"].as_i64().unwrap();
        let mut rng = Random::new(seed);
        assert_eq!(
            pairs(&loot.pick_all(&empty, kind, &cal, now, &mut rng)),
            c["empty"],
            "pick empty {kind} {seed}"
        );
        let mut rng = Random::new(c["own_seed"].as_i64().unwrap());
        assert_eq!(
            pairs(&loot.pick_all(&own, kind, &cal, now, &mut rng)),
            c["own"],
            "pick own {kind} {seed}"
        );
    }
    for c in fx["key_lines"].as_array().unwrap() {
        let kind = c["kind"].as_str().unwrap();
        assert_eq!(
            loot.key_line(&empty, kind),
            c["empty"].as_str().map(str::to_string),
            "key empty {kind}"
        );
        assert_eq!(
            loot.key_line(&own, kind),
            c["own"].as_str().map(str::to_string),
            "key own {kind}"
        );
    }
}
