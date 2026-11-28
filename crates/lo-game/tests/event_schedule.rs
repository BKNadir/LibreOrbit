//! The panel's event calendar against OpenOrbit's `event_schedule.py` (`tests/fixtures/event_schedule.json`, written
//! by `tools/schedule_diff/gen_fixture.py`): the events' intervals, the sections' and major contents' sessions, the
//! manual choices and the next intervals.

use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::event_calendar::EventCalendar;
use lo_game::event_schedule::EventSchedule;
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::Arc;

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
    let cal = EventCalendar::load(&data, Arc::new(Settings::unbound())).unwrap();
    let sched = EventSchedule::load(&data).expect("event_schedule");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/event_schedule.json"))
            .expect("fixture"),
    )
    .expect("json");
    for c in fx["schedule"].as_array().unwrap() {
        let start = c["start"].as_f64().unwrap();
        let bit = c["bit"].as_f64().unwrap();
        let statuses: Map<String, Value> = c["statuses"].as_object().cloned().unwrap_or_default();
        let got = sched.schedule(
            &cal,
            start,
            bit,
            c["always_open"].as_bool().unwrap(),
            &statuses,
        );
        assert_eq!(Value::Object(got), c["expected"], "schedule {}", c["start"]);
    }
    for c in fx["next"].as_array().unwrap() {
        let key = c["key"].as_str().unwrap();
        let now = c["now"].as_f64().unwrap();
        let day = c["day"].as_i64().unwrap();
        let got = sched.next(&cal, key, now, day);
        let want = c["expected"]
            .as_array()
            .map(|a| a.iter().map(|v| v.as_f64().unwrap()).collect::<Vec<f64>>());
        assert_eq!(got, want, "next {key}");
    }
}
