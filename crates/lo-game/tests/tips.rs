//! The hints against OpenOrbit's `tips.py` (`tests/fixtures/tips.json`, written by `tools/tips_diff/gen_fixture.py`):
//! the one-time windows, the level invitations, the features already in use and the event notifications.

use lo_core::settings::Settings;
use lo_game::tips::{self, EXTRA_CPU, GALAXY_GATE, ROCKET_LAUNCHER, SHIP_DESIGN};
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

fn msgs(rows: &[(String, Value)]) -> Value {
    Value::Array(rows.iter().map(|(n, f)| json!([n, f])).collect())
}

#[test]
fn same_as_openorbit() {
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/tips.json"))
            .expect("fixture"),
    )
    .expect("json");
    let settings = Settings::unbound();
    let logs = Mutex::new(Vec::<String>::new());
    let log = |s: &str| logs.lock().unwrap().push(s.to_string());
    let mut p = profile(json!({}));
    let step = |label: &str| {
        fx["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"].as_str() == Some(label))
            .unwrap()
            .clone()
    };
    assert_eq!(
        msgs(&tips::show(&settings, &mut p, 15, &log)),
        step("show15")["msgs"],
        "show15"
    );
    assert_eq!(
        msgs(&tips::show(&settings, &mut p, 3, &log)),
        step("show3")["msgs"],
        "show3"
    );
    assert_eq!(
        msgs(&tips::show(&settings, &mut p, 3, &log)),
        step("show3b")["msgs"],
        "show3b"
    );
    p.d["hints_closed"] = json!([21]);
    assert_eq!(
        msgs(&tips::show(&settings, &mut p, 21, &log)),
        step("show21")["msgs"],
        "show21"
    );
    let mut level_msgs = Vec::new();
    for lv in 1..14 {
        level_msgs.push(msgs(&tips::level(&settings, &mut p, lv, &log)));
    }
    assert_eq!(Value::Array(level_msgs), step("level")["msgs"], "level");
    assert_eq!(p.d["tips_shown"], step("level")["shown"], "shown");
    let rich = profile(
        json!({"items": {"1": "equipment_extra_cpu_jp-01", "2": "equipment_weapon_rocketlauncher_a",
        "3": "resource_ore_prometium"},
        "ships": {"1": {"designs": []}, "2": {"designs": ["ship_design_x"]}},
        "gates": {"gates": {"a": {"parts": [1]}, "b": {"done": 0}}}}),
    );
    let empty = profile(json!({}));
    for kind in [EXTRA_CPU, ROCKET_LAUNCHER, SHIP_DESIGN, GALAXY_GATE, 99] {
        assert_eq!(
            tips::used(&rich, kind),
            fx["used"][kind.to_string()].as_bool().unwrap(),
            "used {kind}"
        );
    }
    for kind in [EXTRA_CPU, GALAXY_GATE] {
        assert_eq!(
            tips::used(&empty, kind),
            fx["used_empty"][kind.to_string()].as_bool().unwrap(),
            "used empty {kind}"
        );
    }
    let specs: Vec<(String, Value)> = vec![
        ("ev1".to_string(), json!({"info": {"text": "curcubitor"}})),
        ("ev2".to_string(), json!({})),
        ("ev3".to_string(), json!({"info": {"text": "empyrian"}})),
    ];
    let periods = Mutex::new(vec![("ev1", 100.0), ("ev3", 200.0)]);
    let period = |k: &str| {
        periods
            .lock()
            .unwrap()
            .iter()
            .find(|(e, _)| *e == k)
            .map_or(0.0, |(_, v)| *v)
    };
    let mut p2 = profile(json!({}));
    assert_eq!(
        msgs(&tips::event_tips(&settings, &mut p2, &specs, &period, &log)),
        fx["events"]["first"],
        "events first"
    );
    assert_eq!(
        msgs(&tips::event_tips(&settings, &mut p2, &specs, &period, &log)),
        fx["events"]["second"],
        "events second"
    );
    periods.lock().unwrap()[0].1 = 150.0;
    assert_eq!(
        msgs(&tips::event_tips(&settings, &mut p2, &specs, &period, &log)),
        fx["events"]["third"],
        "events third"
    );
    assert_eq!(
        p2.d["event_notification"], fx["events"]["state"],
        "events state"
    );
    assert_eq!(
        Value::Array(
            logs.lock()
                .unwrap()
                .iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        ),
        fx["logs"],
        "logs"
    );
}
