//! The auction's period end and panel rules against OpenOrbit's `auction.py` (`tests/fixtures/auction_settle.json`,
//! written by `tools/auction_diff/gen_settle.py`): won, lost, already owned and removed lots, the outbid refund, and
//! the end alarms and auto-bid limits.

use lo_core::settings::{Settings, Values};
use lo_data::GameData;
use lo_game::auction::Auction;
use lo_game::items::ItemData;
use lo_game::shop::Shop;
use lo_save::Profile;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn msgs(rows: &[(String, Value)]) -> Value {
    Value::Array(rows.iter().map(|(n, f)| json!([n, f])).collect())
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let auction = Auction::load(&data).expect("auction");
    let shop = Arc::new(Shop::load(&data).expect("shop"));
    let items = Arc::new(ItemData::load(&data).expect("items"));
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/auction_settle.json"))
            .expect("fixture"),
    )
    .expect("json");
    let now = fx["now"].as_f64().unwrap();
    for (section, auto) in [("settle", false), ("auto", true)] {
        for c in fx[section].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let level = c["level"].as_i64().unwrap();
            let settings = Settings::fixed(Values::clean(&json!({"auction_rivals": level})));
            let mut p = Profile::from_value(
                "test.json",
                json!({"pilot": {"userName": "Tester", "userId": 42},
                   "ships": {"1": {"lootId": "ship_vengeance"}},
                   "auction": c["auction"].clone()}),
            );
            let logs = RefCell::new(Vec::new());
            let log = |s: &str| logs.borrow_mut().push(s.to_string());
            let out = if auto {
                auction.auto(&shop, &items, &settings, &mut p, now, "", &log)
            } else {
                let gains = RefCell::new(Vec::new());
                let mut reward = |_p: &mut Profile, loot: &str, n: i64| -> Vec<(String, Value)> {
                    vec![("Reward".to_string(), json!({"loot": loot, "n": n}))]
                };
                let mut gain = |_p: &mut Profile, kind: &str, n: i64| {
                    gains.borrow_mut().push(json!([kind, n]));
                };
                let mut money = |_p: &Profile| -> Vec<(String, Value)> {
                    vec![("Money".to_string(), json!({}))]
                };
                let mut mail =
                    |_p: &mut Profile, loot: &str, kind: &str, amount: i64, msg_type: i64| {
                        vec![(
                            "Mail".to_string(),
                            json!({"lootId": loot, "auctionType": kind, "amount": amount,
                               "msgType": msg_type, "auctionId": 0}),
                        )]
                    };
                let out = auction.settle(
                    &shop,
                    &items,
                    &settings,
                    &mut p,
                    now,
                    &mut reward,
                    &mut gain,
                    &mut money,
                    &mut mail,
                    "",
                    &log,
                );
                assert_eq!(
                    Value::Array(gains.into_inner()),
                    c["gains"],
                    "{name}: gains"
                );
                out
            };
            assert_eq!(msgs(&out), c["messages"], "{name}: messages");
            let want_log: Vec<Value> = c["log"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| json!(l.as_str().unwrap()))
                .collect();
            let got_log: Vec<Value> = logs
                .into_inner()
                .iter()
                .map(|l| json!(l.as_str()))
                .collect();
            assert_eq!(Value::Array(got_log), Value::Array(want_log), "{name}: log");
            assert_eq!(p.d["auction"], c["after"], "{name}: auction after");
        }
    }
}
