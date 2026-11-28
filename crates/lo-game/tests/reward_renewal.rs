//! The renewal of the daily reward lists against OpenOrbit's `reward_renewal.py` (`tests/fixtures/reward_renewal.json`,
//! written by `tools/reward_diff/gen_fixture.py`): the Monthly Deluxe months and the Bonus Calendars, including the
//! event currencies and the events' own recorded lists.

use lo_core::GameData;
use lo_game::reward_renewal::RewardRenewal;
use serde_json::Value;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let rr = RewardRenewal::load(&data).expect("reward_renewal");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/reward_renewal.json"))
            .expect("fixture"),
    )
    .expect("json");
    for case in fx["deluxe"].as_array().unwrap() {
        let month = case["month"].as_str().unwrap();
        assert_eq!(
            Value::Array(rr.deluxe_list(month)),
            case["rows"],
            "Monthly Deluxe {month}"
        );
    }
    for case in fx["mini"].as_array().unwrap() {
        let event = case["event"].as_str().unwrap();
        let year = case["year"].as_i64().unwrap();
        let currency: Vec<String> = case["currency"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let own_list = case["own"].as_array();
        let own = own_list.map(|rows| (rows.as_slice(), case["own_year"].as_i64().unwrap_or(0)));
        assert_eq!(
            Value::Array(rr.mini_list(event, year, own, &currency)),
            case["rows"],
            "Bonus Calendar {event} {year}"
        );
    }
}
