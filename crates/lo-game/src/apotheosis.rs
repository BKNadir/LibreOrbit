//! Kristallon Apotheosis (`apotheosis.py`), first part: the week and the collection windows (`ensure`). The
//! collection, the boss fight and its rewards come with `world.py`/`event_gate.py`.

use crate::event_calendar::EventCalendar;
use chrono::Datelike;
use lo_core::pytime;
use lo_save::Profile;
use serde_json::Value;

/// `2 * 3600`: the always-open slices.
const SLICE: f64 = 7200.0;

pub struct Apotheosis {
    /// `major_content.json`'s `kristallon_apotheosis`.
    pub d: Value,
}

impl Apotheosis {
    pub fn load(data: &lo_data::GameData) -> Apotheosis {
        let d = data
            .raw("major_content.json")
            .ok()
            .and_then(|v| v.get("kristallon_apotheosis").cloned())
            .unwrap_or(Value::Null);
        Apotheosis { d }
    }

    fn event(&self) -> &str {
        self.d
            .get("event")
            .and_then(Value::as_str)
            .unwrap_or("kristallon_apotheosis")
    }

    /// `active`: the event is open on the calendar.
    pub fn active(&self, cal: &EventCalendar, now: f64) -> bool {
        cal.active(now).iter().any(|k| k == self.event())
    }

    /// `window`: `(open, start of the open window)`. Monday-Saturday windows, or two-hour slices with the panel's
    /// "Session events always open" setting.
    pub fn window(&self, now: f64, always_open: bool) -> (bool, Option<f64>) {
        if always_open {
            let a = now - now % SLICE;
            return (true, Some(a));
        }
        let days: Vec<i64> = self
            .d
            .get("days")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_else(|| (0..7).collect());
        let windows: Vec<(String, String)> = self
            .d
            .get("windows")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|w| {
                        Some((
                            w.get(0)?.as_str()?.to_string(),
                            w.get(1)?.as_str()?.to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(t) = pytime::localtime(now.floor() as i64) else {
            return (false, None);
        };
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for day in -1..=2i64 {
            let date = t.at.date() + chrono::Duration::days(day);
            if !days.contains(&pytime::weekday(date)) {
                continue;
            }
            let base = date.and_hms_opt(0, 0, 0).unwrap_or(t.at);
            for (a, b) in &windows {
                let (Some(ah), Some(am)) = (hm(a).0, hm(a).1) else {
                    continue;
                };
                let (Some(bh), Some(bm)) = (hm(b).0, hm(b).1) else {
                    continue;
                };
                let start = base + chrono::Duration::minutes(ah * 60 + am);
                let end = base + chrono::Duration::minutes(bh * 60 + bm);
                spans.push((epoch(&start), epoch(&end)));
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (a, b) in &spans {
            if *a <= now && now < *b {
                return (true, Some(*a));
            }
        }
        (false, None)
    }

    /// `week_id`: `%d-W%02d` from the ISO calendar.
    pub fn week_id(now: f64) -> String {
        let Some(t) = pytime::localtime(now.floor() as i64) else {
            return String::new();
        };
        let iso = t.at.date().iso_week();
        format!("{}-W{:02}", iso.year(), iso.week())
    }

    /// `ensure`: week and window changes -> the legacy keys to send (start/end of collection, the weekly ranking
    /// rewards come with the ranking system).
    pub fn ensure(
        &self,
        p: &mut Profile,
        always_open: bool,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<&'static str> {
        let mut keys = Vec::new();
        let week = Self::week_id(now);
        if p.d["apotheosis"].get("week").and_then(Value::as_str) != Some(week.as_str()) {
            if p.d["apotheosis"]
                .get("week")
                .and_then(Value::as_str)
                .is_some()
            {
                // the finished week's virtual ranking rewards come with the ranking system
            }
            p.d["apotheosis"] = serde_json::json!({
                "week": week, "level": 1, "defeats": 0, "participation": 0,
                "last_hit": 0, "damage": 0,
            });
            p.mark_dirty();
        }
        let (open, start) = self.window(now, always_open);
        let state = p.d["apotheosis"]
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let windowed = p.d["apotheosis"].get("windowed").and_then(Value::as_f64);
        if open && start.is_some() && windowed != start && state != "boss" {
            if let Some(st) = p.d["apotheosis"].as_object_mut() {
                st.insert("windowed".into(), serde_json::json!(start));
                st.insert("points".into(), serde_json::json!(0));
                st.insert("state".into(), serde_json::json!("collecting"));
                st.remove("resume");
            }
            p.mark_dirty();
            keys.push("kristallon_apotheosis_start_event");
            log("   Kristallon Apotheosis: collection started");
        } else if state == "collecting" && !open {
            if let Some(st) = p.d["apotheosis"].as_object_mut() {
                st.insert("state".into(), serde_json::json!("finished"));
            }
            p.mark_dirty();
            keys.push("kristallon_apotheosis_not_completed");
        } else if state == "boss" {
            let base = p.d["apotheosis"]
                .get("boss_start")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let wait = ["cooldown_sec", "combat_sec", "closing_sec"]
                .iter()
                .map(|k| self.d.get(*k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>();
            if now >= base + wait {
                if let Some(st) = p.d["apotheosis"].as_object_mut() {
                    st.insert("state".into(), serde_json::json!("finished"));
                }
                p.mark_dirty();
            }
        }
        keys
    }
}

/// `HH:MM` -> (hours, minutes).
fn hm(s: &str) -> (Option<i64>, Option<i64>) {
    let mut it = s.split(':');
    let h = it.next().and_then(|v| v.parse::<i64>().ok());
    let m = it.next().and_then(|v| v.parse::<i64>().ok());
    (h, m)
}

/// A local `NaiveDateTime` as the epoch seconds `pytime` uses.
fn epoch(t: &chrono::NaiveDateTime) -> f64 {
    // the local wall clock to UTC through `pytime`'s offset: `localtime`'s inverse is not exposed, so use the
    // offset of that instant (`at` - localtime(now)'s UTC): compute via the same date's local offset.
    match pytime::localtime(t.and_utc().timestamp()) {
        Some(l) => {
            let delta = l.at - *t;
            (t.and_utc().timestamp() - delta.num_seconds()) as f64
        }
        None => t.and_utc().timestamp() as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lo_data::GameData;
    use std::path::Path;

    fn apo() -> Apotheosis {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        Apotheosis::load(&GameData::new(dir.canonicalize().expect("data"), None))
    }

    #[test]
    fn the_evening_window_is_open() {
        let a = apo();
        let now = pytime::now();
        let (open, start) = a.window(now, true);
        assert!(open);
        assert!(start.is_some_and(|s| s <= now));
        assert!(Apotheosis::week_id(now).contains("-W"));
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let data = GameData::new(dir.canonicalize().expect("data"), None);
        let settings = std::sync::Arc::new(lo_core::settings::Settings::unbound());
        let cal = EventCalendar::load(&data, settings).expect("calendar");
        assert!(
            a.active(&cal, now),
            "apotheosis is not active in the calendar"
        );
    }
}
