//! Event points against OpenOrbit's `event_points.py` (`tests/fixtures/event_points.json`, written by
//! `tools/points_diff/gen_fixture.py`): the scoring events, the thresholds and their rewards, kills, gate points, the
//! participation and the end-of-event rewards.

use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::event_calendar::EventCalendar;
use lo_game::event_points::EventPoints;
use lo_game::map_links::MapLinks;
use lo_game::rankings::Rankings;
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

fn marker(_p: &mut Profile, loot: &str, n: i64) -> Vec<(String, Value)> {
    vec![(
        "LegacyModule".to_string(),
        json!({"message": format!("GIVE|{loot}|{n}")}),
    )]
}

fn prize(_p: &mut Profile, loot: &str, n: i64) -> Vec<(String, Value)> {
    vec![(
        "LegacyModule".to_string(),
        json!({"message": format!("PRIZE|{loot}|{n}")}),
    )]
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let settings = Arc::new(Settings::unbound());
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/event_points.json"))
            .expect("fixture"),
    )
    .expect("json");
    let links = MapLinks::load(&data).expect("links");
    let points = EventPoints::load(&data).expect("event_points");
    assert_eq!(
        Value::Array(points.events().into_iter().map(Value::String).collect()),
        fx["events"],
        "events"
    );
    let mut cal = EventCalendar::load(&data, settings.clone()).unwrap();
    cal.configure(&["--event=blacklight_surge,pirate_raid,hatching_out".to_string()]);
    let now = 1_790_000_000.0;
    let mut p = profile(json!({"pilot": {"factionId": 1}, "event_points": {}}));
    let mut give = marker;
    let steps = [
        ("add2000", 0),
        ("add2000b", 1),
        ("score5", 2),
        ("kill_own", 3),
        ("kill_enemy", 4),
        ("gate_alpha", 5),
    ];
    for (label, step) in steps {
        let rows: Vec<(String, Value)> = match step {
            0 | 1 => points.add(&mut p, "blacklight_surge", 2000, &cal, now, &mut give),
            2 => {
                points.score(&mut p, "blacklight_surge", 5, &cal, now);
                Vec::new()
            }
            3 => points.on_kill(&mut p, &links, 1, "174", &cal, now, &mut give),
            4 => points.on_kill(&mut p, &links, 5, "174", &cal, now, &mut give),
            _ => points.gate(&mut p, "alpha", &cal, now, &mut give),
        };
        let want = fx["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"].as_str() == Some(label))
            .unwrap();
        assert_eq!(msgs(&rows), want["msgs"], "{label} messages");
        assert_eq!(p.d["event_points"], want["state"], "{label} state");
    }
    // the ended events: the state's rewards and the log
    let mut cal = EventCalendar::load(&data, settings).unwrap();
    cal.configure(&["--event=none".to_string()]);
    let ranks = Rankings::load(&data).expect("rankings");
    let mut p2 = profile(json!({"pilot": {"factionId": 1}, "event_points": {}}));
    for ev in fx["tick"]["inactive"].as_array().unwrap() {
        let ev = ev.as_str().unwrap();
        p2.d["event_points"][ev] = json!({"period": null, "points": 5, "progress": 100,
                                           "threshold": 0, "joined": true});
    }
    let logs = std::sync::Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let mut money = |_p: &Profile| vec![("LegacyModule".to_string(), json!({"message": "MONEY"}))];
    let mut engine = EventPoints::load(&data).expect("event_points");
    let mut prize = prize;
    let rows = engine.tick(
        &mut p2,
        &cal,
        &ranks,
        now + 10.0,
        &mut prize,
        &mut money,
        &log,
    );
    assert_eq!(msgs(&rows), fx["tick"]["msgs"], "tick messages");
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["tick"]["logs"],
        "tick logs"
    );
    assert_eq!(p2.d["event_points"], fx["tick"]["state"], "tick state");
}
