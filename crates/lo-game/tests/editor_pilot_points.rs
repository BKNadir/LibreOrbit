//! The editor's Pilot tab against `save_editor.pilot_points` (fixture written by the Python; default cap).

use lo_data::GameData;
use lo_game::skill_tree::SkillTree;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::PathBuf;

#[test]
fn pilot_points_like_openorbit() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::new(dir.join("../../data"), None);
    let tree = SkillTree::load(&data).unwrap();
    let doc = json!({
        "pilot": {"level": 5},
        "skills": {"level": {}, "points": 3, "converted": 5, "resets": 0},
        "gates": {"log_disk": 10, "gates": {}}
    });
    let mut p = Profile::from_value("x.json", doc);
    let got = tree.pilot_points(&mut p, None);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("tests/fixtures/editor_pilot_points.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(got, want);
}
