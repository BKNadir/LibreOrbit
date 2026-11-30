//! The editor's random-attribute records against `save_editor.rng_record` (fixture from the Python: unstable
//! module, particle cannon, QFC and an item with no record).

use lo_data::GameData;
use lo_game::editor::rng_record;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::PathBuf;

#[test]
fn rng_record_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let doc = json!({
        "unstable": {"5": {"attribute": [["damage", 2]], "right": 3, "ships": ["ship_goliath"]}},
        "particle": {"6": {"attribute": [["cannon_damage_thermal", 5]], "right": 2, "star": 1}},
        "qfc": {"7": {"attributes": [["damage", 3]], "level": 4, "ship": "1"}}
    });
    let p = Profile::from_value("x.json", doc);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_rng_record.json")).unwrap(),
    )
    .unwrap();
    let cases = [
        ("module", 5, "equipment_shipupgrade_dmg-x1"),
        ("pc", 6, "equipment_weapon_cannon_c-helios"),
        ("qfc", 7, "equipment_core_ax-10"),
        ("plain", 8, "resource_ore_prometium"),
    ];
    for (k, iid, loot) in cases {
        let got = rng_record(&data, &p, iid, loot).unwrap_or(Value::Null);
        assert_eq!(got, want[k], "{k}");
    }
}
