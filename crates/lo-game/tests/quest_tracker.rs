//! Quest progress against OpenOrbit's `quest_tracker.py` (`tests/fixtures/quest_tracker.json`, written by
//! `tools/quest_tracker_diff/gen_fixture.py`): the event measurement, the ammo types and the advance of a quest.

use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::event_calendar::EventCalendar;
use lo_game::quest_tracker::{Measure, advance, ammo_kind, measure};
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Arc;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn msg_json(msgs: &[(String, Value)]) -> Value {
    Value::Array(msgs.iter().map(|(n, f)| json!([n, f])).collect())
}

fn measure_json(m: &Measure) -> Value {
    match m {
        Measure::Zero => json!(0),
        Measure::Add(n) => {
            if n.fract() == 0.0 {
                json!(*n as i64)
            } else {
                json!(*n)
            }
        }
        Measure::Set(n) => json!(["set", n]),
    }
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let cal = EventCalendar::load(&data, Arc::new(Settings::unbound())).expect("calendar");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/quest_tracker.json"))
            .expect("fixture"),
    )
    .expect("json");
    for c in fx["measure"].as_array().unwrap() {
        let kw: Map<String, Value> = c["kw"].as_object().cloned().unwrap_or_default();
        let map_id = c["map_id"].as_i64();
        let got = measure(&c["c"], c["kind"].as_str().unwrap(), &kw, map_id);
        assert_eq!(
            measure_json(&got),
            c["result"],
            "measure {} {}",
            c["c"]["id"],
            c["kind"]
        );
    }
    for pair in fx["ammo"].as_array().unwrap() {
        assert_eq!(
            ammo_kind(pair[0].as_str().unwrap()),
            pair[1].as_str().unwrap()
        );
    }
    let mut root_case = fx["root"].clone();
    let mut vals: Map<String, Value> = fx["vals0"].as_object().cloned().unwrap_or_default();
    let mut p = Profile::from_value("test.json", fx["profile"].clone());
    let now = 1_790_000_000.0;
    for step in fx["advance"].as_array().unwrap() {
        let kw: Map<String, Value> = step["kw"].as_object().cloned().unwrap_or_default();
        let (msgs, done) = advance(
            &mut p,
            &mut root_case,
            &mut vals,
            step["kind"].as_str().unwrap(),
            &kw,
            step["map_id"].as_i64(),
            true,
            &cal,
            now,
            None,
        );
        assert_eq!(
            msg_json(&msgs),
            step["messages"],
            "messages {}",
            step["kind"]
        );
        assert_eq!(
            Value::Object(vals.clone()),
            step["vals"],
            "vals {}",
            step["kind"]
        );
        assert_eq!(
            done,
            step["done"].as_bool().unwrap(),
            "done {}",
            step["kind"]
        );
    }
}
