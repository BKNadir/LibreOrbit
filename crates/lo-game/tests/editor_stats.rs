//! The editor's statistics tab against `save_editor.stats` (fixture written by the Python on a synthetic profile; the
//! registration days and the rank points that include them are normalised: they move with the date).

use lo_data::GameData;
use lo_game::editor::stats;
use lo_game::ranks::Ranks;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::PathBuf;

fn normalize(v: &mut Value) {
    if let Some(p) = v.get_mut("points").and_then(Value::as_object_mut) {
        for k in ["daysSinceRegistration", "rankPoints"] {
            p.insert(k.into(), Value::Null);
        }
    }
}

#[test]
fn stats_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let ranks = Ranks::load(&data).unwrap();
    let doc = json!({
        "pilot": {"ep": 100, "honourPoints": 5, "factionId": 1, "level": 5},
        "created": "2026-01-01 00:00:00",
        "ship": {"typeId": "ship_liberator", "hitPoints": 1000, "hitMax": 1000},
        "ships": {"1": {"lootId": "ship_liberator", "hangarId": 1, "active_config": "1",
                        "configs": {"1": {}}}},
        "active_ship": "1", "position": {"mapId": 1, "x": 0, "y": 0},
        "counters": {"npc": {"84": 3, "152": 1}, "player": {"ship_goliath": 2},
                     "death_by_enemy": 4, "death_by_radiation": 1, "death_other": 2,
                     "quest": 3, "friendly": 1, "phoenix": 2},
        "gates": {"gates": {"alpha": {"done": 2}}},
        "gate_times": {"alpha": {"best": 100, "last": 120, "number": 3}},
        "pve": {"ebl": {"best": 5}}, "labyrinth": {"hunts": 7}, "mimesis": {"trips": [3, 9]},
        "play_sec": 1000
    });
    let mut p = Profile::from_value("x.json", doc);
    let mut got = stats(&ranks, &data, &mut p, 1_790_000_000.0);
    let mut want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_stats.json")).unwrap(),
    )
    .unwrap();
    normalize(&mut want);
    normalize(&mut got);
    assert_eq!(got, want);
}
