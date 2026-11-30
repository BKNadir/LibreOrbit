//! `panel.py`'s `/api/live`: the game server's `live_status.json` (`live_status.py`), with the events' names. The
//! standalone panel has no process manager: a fresh file counts only while the game port listens.

use lo_core::Layout;
use serde_json::{Value, json};

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// `/api/live`.
pub fn live(layout: &Layout, logs: &std::path::Path) -> Value {
    let running = crate::status_api::listening(8081) || crate::status_api::listening(7771);
    let d = std::fs::read_to_string(logs.join("live_status.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(Value::is_object);
    let fresh = d
        .as_ref()
        .and_then(|d| d.get("time").and_then(Value::as_f64))
        .is_some_and(|t| now() - t <= 15.0);
    let Some(mut d) = d else {
        return json!({"exists": false, "server_running": running});
    };
    if !running || !fresh {
        return json!({"exists": false, "server_running": running});
    }
    // The events' names (event_calendar's data; the panel's language is English).
    let events = std::fs::read_to_string(layout.data.join("events.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("events").and_then(Value::as_object).cloned())
        .unwrap_or_default();
    let names: Vec<Value> = d["events"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| {
            let key = k.as_str().unwrap_or("");
            json!(
                events
                    .get(key)
                    .and_then(|e| e.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or(key)
            )
        })
        .collect();
    if let Some(m) = d.as_object_mut() {
        m.insert("event_names".into(), Value::Array(names));
    }
    let age = (now() - d.get("time").and_then(Value::as_f64).unwrap_or(0.0)).max(0.0);
    json!({"exists": true, "server_running": true, "age": age, "state": d})
}
