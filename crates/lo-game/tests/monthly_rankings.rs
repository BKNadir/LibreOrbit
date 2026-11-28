//! The monthly rankings against OpenOrbit's `monthly_rankings.py` (`tests/fixtures/monthly_rankings.json`, written by
//! `tools/monthly_diff/gen_fixture.py`): the month's record, the rows and the payout of a month that ended.

use lo_data::GameData;
use lo_game::monthly_rankings::{self as mr, MODES, MonthlyRankings};
use lo_game::rankings::Rankings;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn profile(d: Value) -> Profile {
    Profile::from_value("test.json", d)
}

fn rows(v: &[mr::Row]) -> Value {
    Value::Array(
        v.iter()
            .map(|(r, n, val, me, at)| json!([r, n, val, me, at]))
            .collect(),
    )
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let ranks = Rankings::load(&data).expect("rankings");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(
            root().join("crates/lo-game/tests/fixtures/monthly_rankings.json"),
        )
        .expect("fixture"),
    )
    .expect("json");
    let now = fx["now"].as_f64().unwrap();
    assert_eq!(mr::month(now), fx["cur"].as_str().unwrap(), "month");
    let mut p = profile(json!({"pilot": {"userName": "Tester"}}));
    for v in [100, 300, 200, 50] {
        mr::record(&mut p, "astral", v, now);
    }
    mr::record(&mut p, "ebl", 7, now);
    assert_eq!(p.d["monthly"], fx["record"], "record");
    assert_eq!(
        rows(&mr::rows(&p, "astral", None, now)),
        fx["rows_astral"],
        "rows astral"
    );
    assert_eq!(
        rows(&mr::rows(&p, "ebl", None, now)),
        fx["rows_ebl"],
        "rows ebl"
    );
    let (top, me) = mr::table(&p, "astral", None, 10, now);
    assert_eq!(rows(&top), fx["table_astral"]["top"], "table top");
    let (r, n, val, is_me, at) = me;
    assert_eq!(
        json!([r, n, val, is_me, at]),
        fx["table_astral"]["me"],
        "table me"
    );
    for c in fx["titles"].as_array().unwrap() {
        let mode = c["mode"].as_str().unwrap();
        let key = c["key"].as_str().unwrap();
        let default = c["default"].as_str().unwrap();
        assert_eq!(
            mr::title_for(&ranks, mode, key, default),
            c["expected"].as_str().unwrap(),
            "title {mode}"
        );
    }
    // the ended month's payout
    let old = "2025-01";
    let mut p = profile(json!({"pilot": {"userName": "Tester"}, "monthly": {
        "astral": {"month": {"key": old, "best": 900, "runs": [300, 300, 300]}},
        "ebl": {"month": {"key": old, "best": 12}}}}));
    let gains = Mutex::new(Vec::<Value>::new());
    let logs = Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let mut reward = |_p: &mut Profile, loot: &str, n: i64| {
        vec![(
            "LegacyModule".to_string(),
            json!({"message": format!("REWARD|{loot}|{n}")}),
        )]
    };
    let mut gain = |p: &mut Profile, kind: &str, n: i64| {
        gains.lock().unwrap().push(json!({kind: n}));
        let field = if kind == "honor" {
            "honourPoints"
        } else {
            kind
        };
        let cur = p.d["pilot"]
            .get(field)
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64;
        p.d["pilot"][field] = json!(cur + n);
    };
    let engine = MonthlyRankings::new();
    let msgs = engine.login_msgs(&mut p, &ranks, now, &mut reward, &mut gain, &log);
    let out: Vec<Value> = msgs.iter().map(|(n, f)| json!([n, f])).collect();
    assert_eq!(Value::Array(out), fx["settle"]["msgs"], "settle msgs");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["settle"]["logs"],
        "settle logs"
    );
    assert_eq!(
        Value::Array(gains.lock().unwrap().clone()),
        fx["settle"]["gains"],
        "gains"
    );
    assert_eq!(p.d["monthly"], fx["settle"]["monthly"], "settle monthly");
    assert_eq!(p.d["pilot"], fx["settle"]["pilot"], "settle pilot");
    let _ = MODES;
}
