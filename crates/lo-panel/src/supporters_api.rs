//! `panel.py`'s `/api/supporters`: the recent Buy Me a Coffee supporters (visible ones, ten minute cache, an empty
//! list when the network is unavailable).

use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const URL: &str =
    "https://app.buymeacoffee.com/api/creators/slug/kaanumay/coffees?web=1&page=1&per_page=20";

type Cache = Mutex<Option<(Instant, Vec<String>)>>;

fn cached() -> &'static Cache {
    static C: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

fn fetch() -> Vec<String> {
    let out = std::process::Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "6",
            "-A",
            "Mozilla/5.0",
            "-H",
            "Accept: application/json",
            URL,
        ])
        .output();
    let Ok(out) = out else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for x in v["data"].as_array().into_iter().flatten() {
        if x.get("support_visibility").and_then(Value::as_i64) != Some(1) {
            continue;
        }
        if let Some(n) = x.get("supporter_name").and_then(Value::as_str) {
            let n = n.trim().to_string();
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
            }
        }
    }
    names
}

/// `/api/supporters`.
pub fn supporters() -> Value {
    let mut c = cached().lock().unwrap_or_else(|e| e.into_inner());
    let fresh = c
        .as_ref()
        .is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(600));
    if !fresh {
        let names = fetch();
        // An offline fetch is retried at once in OpenOrbit (its cache stays empty): keep the empty answer for a
        // while so a page render does not hit the network every time.
        *c = Some((Instant::now(), names));
    }
    let names = c.as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
    json!({"names": names})
}
