//! The editor's random-attribute pools against `save_editor.rng_pool` (fixture from the Python: unstable module,
//! cannon, breaker, driver and QFC).

use lo_data::GameData;
use lo_game::editor::rng_pool;
use serde_json::Value;
use std::path::PathBuf;

#[test]
fn rng_pool_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_rng_pool.json")).unwrap(),
    )
    .unwrap();
    for (loot, expected) in want.as_object().unwrap() {
        assert_eq!(rng_pool(&data, loot).as_ref(), Some(expected), "{loot}");
    }
}
