//! The editor's ship picker against `ship_module.all_ships` (fixture from the Python).

use lo_data::GameData;
use lo_game::ship_module::ShipModules;
use serde_json::Value;
use std::path::PathBuf;

#[test]
fn all_ships_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let modules = ShipModules::load(&data).unwrap();
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_all_ships.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(serde_json::json!(modules.all_ships()), want);
}
