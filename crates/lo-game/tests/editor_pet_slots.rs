//! The editor's P.E.T. open slots and HEAT level against `pet.Pet.open_slots`/`heat_lv` (fixture from the Python).

use lo_data::GameData;
use lo_game::items::ItemData;
use lo_game::pet::{heat_lv, open_slots};
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::PathBuf;

#[test]
fn pet_slots_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let items = ItemData::load(&data).unwrap();
    let doc = json!({
        "pet": {"level": 5, "slot": {"lasers": 2, "generators": 2, "gears": 1, "protocols": 1, "heat": 1},
                "heat": 120},
        "ships": {"1": {"lootId": "ship_liberator", "active_config": "1", "configs": {"1": {}},
                        "pet_config": {"1": {"generators": [10, 11, 12], "lasers": [10]}}}},
        "active_ship": "1"
    });
    let mut p = Profile::from_value("x.json", doc);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_pet_slots.json")).unwrap(),
    )
    .unwrap();
    for (slot, n) in want["slots"].as_object().unwrap() {
        assert_eq!(json!(open_slots(&items, &mut p, slot)), *n, "{slot}");
    }
    assert_eq!(
        json!(heat_lv(&items, &mut p, 1_790_000_000.0)),
        want["heat_lv"]
    );
}
