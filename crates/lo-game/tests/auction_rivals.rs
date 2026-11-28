//! The auction's virtual rivals against OpenOrbit's `auction.py` (`tests/fixtures/auction_rivals.json`, written by
//! `tools/auction_diff/gen_fixture.py`): the plans seeded by lot, period and level, and the bids they place.

use lo_data::GameData;
use lo_game::auction::Auction;
use serde_json::Value;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn lot(v: &Value) -> (String, String, String, i64, bool, i64) {
    (
        v["loot"].as_str().unwrap_or("").to_string(),
        v["group"].as_str().unwrap_or("").to_string(),
        v["type"].as_str().unwrap_or("").to_string(),
        v["count"].as_i64().unwrap_or(0),
        v["instant"].as_bool().unwrap_or(false),
        v["price"].as_i64().unwrap_or(0),
    )
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let auction = Auction::load(&data).expect("auction");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/auction_rivals.json"))
            .expect("fixture"),
    )
    .expect("json");
    for c in fx["cases"].as_array().unwrap() {
        let l = lot(&c["lot"]);
        let end = c["end"].as_i64().unwrap();
        let level = c["level"].as_i64().unwrap();
        match auction.plan(&l, end, level) {
            None => assert!(c["plan"].is_null(), "plan expected for {} {level}", l.0),
            Some(p) => {
                let want = &c["plan"];
                assert_eq!(
                    p.budget,
                    want["budget"].as_i64().unwrap(),
                    "budget {} {level}",
                    l.0
                );
                let steps: Vec<Value> = p
                    .steps
                    .iter()
                    .map(|(t, a)| serde_json::json!([t, a]))
                    .collect();
                assert_eq!(Value::Array(steps), want["steps"], "steps {} {level}", l.0);
                assert_eq!(
                    p.name,
                    want["name"].as_str().unwrap(),
                    "name {} {level}",
                    l.0
                );
                assert_eq!(p.id, want["id"].as_i64().unwrap(), "id {} {level}", l.0);
            }
        }
        for r in c["rivals"].as_array().unwrap() {
            let now = r["now"].as_f64().unwrap();
            let bid = r["bid"]
                .as_object()
                .map(|b| (b["bid"].as_i64().unwrap(), b["time"].as_i64().unwrap()));
            let (v, name, id) = auction.rival(&l, end, now, bid, level);
            assert_eq!(
                v,
                r["value"].as_i64().unwrap(),
                "value {} {level} {now}",
                l.0
            );
            assert_eq!(name, r["name"].as_str().unwrap(), "name {} {level}", l.0);
            assert_eq!(id, r["id"].as_i64().unwrap(), "id {} {level}", l.0);
        }
    }
}
