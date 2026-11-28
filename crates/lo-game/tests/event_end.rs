//! Event ends against OpenOrbit's `event_end.py` (`tests/fixtures/event_end.json`, written by
//! `tools/eventend_diff/gen_fixture.py`): the currencies turned into honor, the CPUs and the Byte Remnant deleted and
//! the Frozen Labyrinth title.

use lo_core::GameData;
use lo_core::settings::Settings;
use lo_game::event_calendar::EventCalendar;
use lo_game::event_end::EventEnd;
use lo_game::items::ItemData;
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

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

fn msgs(rows: &[(String, Value)]) -> Value {
    Value::Array(rows.iter().map(|(n, f)| json!([n, f])).collect())
}

fn resource(_p: &mut Profile, loot: &str, total: i64, n: i64) -> Vec<(String, Value)> {
    vec![(
        "LegacyModule".to_string(),
        json!({"message": format!("RES|{loot}|{total}|{n}")}),
    )]
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let items = ItemData::load(&data).expect("items");
    let end = EventEnd::load(&data).expect("event_end");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/event_end.json"))
            .expect("fixture"),
    )
    .expect("json");
    let now = fx["now"].as_f64().unwrap();
    let settings = Arc::new(Settings::unbound());
    let cal = |args: &[&str]| {
        let mut c = EventCalendar::load(&data, settings.clone()).unwrap();
        c.configure(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        c
    };
    let active = cal(&["--event=halloween,empyrian"]);
    let none = cal(&["--event=none"]);
    // A: the currencies left over
    let mut p = profile(json!({"pilot": {"factionId": 1}, "other_items": {
        "resource_collectable_candy-corn": 3, "resource_collectable_golden-candy-corn": 2,
        "resource_collectable_luminium": 5, "resource_battle-pass-key": 2}}));
    let logs = std::sync::Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let mut resource = resource;
    let first = end.tick(&mut p, &active, &items, &mut resource, now, &log);
    assert_eq!(msgs(&first), fx["A"]["first"], "A first");
    let second = end.tick(&mut p, &none, &items, &mut resource, now, &log);
    assert_eq!(msgs(&second), fx["A"]["second"], "A second");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["A"]["logs"],
        "A logs"
    );
    assert_eq!(p.d["pilot"]["honourPoints"], fx["A"]["honor"], "A honor");
    assert_eq!(
        p.d.get("other_items").cloned().unwrap_or(json!({})),
        fx["A"]["items"],
        "A items"
    );
    assert_eq!(
        p.d.get("event_end").cloned().unwrap_or(json!({})),
        fx["A"]["state"],
        "A state"
    );
    // B: the CPU removed
    let mut p = profile(json!({"pilot": {}, "event_end": {"plutus": now},
        "ammunition": {"ammunition_specialammo_bountiful-alien-cpu-normal": 2}}));
    let logs = std::sync::Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let rows = end.tick(&mut p, &none, &items, &mut resource, now, &log);
    assert_eq!(msgs(&rows), fx["B"]["msgs"], "B msgs");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["B"]["logs"],
        "B logs"
    );
    assert_eq!(
        p.d.get("ammunition").cloned().unwrap_or(json!({})),
        fx["B"]["ammunition"],
        "B ammo"
    );
    assert_eq!(
        p.d.get("event_end").cloned().unwrap_or(json!({})),
        fx["B"]["state"],
        "B state"
    );
    // C: Byte Remnant after 24 h
    let mut p = profile(
        json!({"pilot": {}, "event_cleanup": {"mimesis_mutiny": now - 25.0 * 3600.0},
        "other_items": {"resource_collectable_byte-remnant": 4}}),
    );
    let logs = std::sync::Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let rows = end.tick(&mut p, &none, &items, &mut resource, now, &log);
    assert_eq!(msgs(&rows), fx["C"]["msgs"], "C msgs");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["C"]["logs"],
        "C logs"
    );
    assert_eq!(
        p.d.get("other_items").cloned().unwrap_or(json!({})),
        fx["C"]["items"],
        "C items"
    );
    assert_eq!(
        p.d.get("event_cleanup").cloned().unwrap_or(json!({})),
        fx["C"]["cleanup"],
        "C cleanup"
    );
    // D: the Frozen Labyrinth title
    let mut p =
        profile(json!({"pilot": {}, "event_end": {"labyrinth": now}, "labyrinth": {"hunts": 3}}));
    let logs = std::sync::Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let rows = end.tick(&mut p, &none, &items, &mut resource, now, &log);
    assert_eq!(msgs(&rows), fx["D"]["msgs"], "D msgs");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["D"]["logs"],
        "D logs"
    );
    assert_eq!(p.d["achievements"]["titles"], fx["D"]["titles"], "D titles");
    assert_eq!(
        p.d.get("event_end").cloned().unwrap_or(json!({})),
        fx["D"]["state"],
        "D state"
    );
}
