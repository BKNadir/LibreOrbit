//! The panel's event calendar (`event_schedule.py`): the events' intervals, the map sections' sessions and the major
//! contents' sessions (Vortex, World Boss, Kristallon, Mimesis, Title Frenzy) over `[start, bit)`.

use crate::event_calendar::EventCalendar;
use chrono::{Datelike, NaiveDate, TimeDelta};
use lo_data::GameData;
use serde_json::{Map, Value, json};

pub struct EventSchedule {
    /// `major_content.json` (the major contents' sessions).
    big: Value,
    /// `extra_events.json` (Title Frenzy's sessions).
    ex: Value,
}

fn dt(t: f64) -> chrono::NaiveDateTime {
    lo_core::pytime::from_timestamp(t).unwrap_or_default()
}

fn ts(d: chrono::NaiveDateTime) -> f64 {
    lo_core::pytime::timestamp(d)
}

fn day_start(date: NaiveDate) -> chrono::NaiveDateTime {
    date.and_hms_opt(0, 0, 0)
        .unwrap_or_else(|| NaiveDate::MIN.and_hms_opt(0, 0, 0).unwrap())
}

/// `_days`: the day starts touching `[a, b)` (the previous day too).
fn days(a: f64, b: f64) -> Vec<NaiveDate> {
    let mut out = Vec::new();
    let mut d = dt(a).date() - TimeDelta::days(1);
    loop {
        let start = day_start(d);
        if ts(start) >= b || out.len() > 4000 {
            break;
        }
        out.push(d);
        d += TimeDelta::days(1);
    }
    out
}

/// `_hm("HH:MM")`: the seconds from midnight.
fn hm(s: &str) -> f64 {
    let (h, m) = s.split_once(':').unwrap_or((s, "0"));
    (h.parse::<f64>().unwrap_or(0.0) * 3600.0 + m.parse::<f64>().unwrap_or(0.0) * 60.0).round()
}

fn secs(v: Option<&Value>, default: f64) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(default)
}

fn weekday(d: NaiveDate) -> i64 {
    i64::from(d.weekday().num_days_from_monday())
}

fn iso_weekday(d: NaiveDate) -> i64 {
    weekday(d) + 1
}

/// `_starts`: the daily starts touching `[a, b)` (`days_allowed` empty: every day).
fn starts(
    a: f64,
    b: f64,
    times: &[f64],
    days_allowed: &[i64],
    duration: f64,
) -> Vec<(f64, NaiveDate)> {
    let mut out = Vec::new();
    for d in days(a, b) {
        if !days_allowed.is_empty() && !days_allowed.contains(&weekday(d)) {
            continue;
        }
        let base = ts(day_start(d));
        for t in times {
            let s = base + t;
            if s < b && s + duration > a {
                out.push((s, d));
            }
        }
    }
    out
}

/// `_clip` + `_merge` of the daily windows.
fn daily(a: f64, b: f64, hours: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut iv: Vec<(f64, f64)> = Vec::new();
    for d in days(a, b) {
        let base = ts(day_start(d));
        for (x, y) in hours {
            iv.push((base + x * 3600.0, base + y * 3600.0));
        }
    }
    iv.retain(|(s, e)| *e > a && *s < b);
    for (s, e) in iv.iter_mut() {
        *s = s.max(a);
        *e = e.min(b);
    }
    iv.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (s, e) in iv {
        if let Some(last) = out.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
            continue;
        }
        out.push((s, e));
    }
    out
}

/// `_cut`: the session intervals cut with the event's open intervals (the flag is kept).
fn cut(iv: &[[f64; 3]], active: &[[f64; 2]]) -> Vec<Value> {
    let mut out = Vec::new();
    for [s, e, flag] in iv {
        for [p, q] in active {
            let (a, b) = ((*s).max(*p), (*e).min(*q));
            if a < b {
                out.push(json!([a, b, flag]));
            }
        }
    }
    out
}

impl EventSchedule {
    pub fn load(data: &GameData) -> Result<EventSchedule, String> {
        Ok(EventSchedule {
            big: data.load("major_content.json").unwrap_or(Value::Null),
            ex: data.load("extra_events.json").unwrap_or(Value::Null),
        })
    }

    /// `sessions`: the major contents' sessions -> `[(uid, event, [[start, end, flag]])]`.
    fn sessions(&self, a: f64, b: f64) -> Vec<(String, Option<String>, Vec<[f64; 3]>)> {
        let mut out: Vec<(String, Option<String>, Vec<[f64; 3]>)> = Vec::new();
        if let Some(v) = self.big.get("vortex").filter(|v| v.is_object()) {
            let duration = secs(v.get("session_sec"), 900.0);
            let double = v.get("double_hour").and_then(Value::as_str);
            let double_days: Vec<i64> = v["double_days"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .collect();
            let times: Vec<f64> = v["sessions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(hm)
                .collect();
            let ranges: Vec<[f64; 3]> = starts(a, b, &times, &[], duration)
                .into_iter()
                .map(|(s, d)| {
                    let base = ts(day_start(d));
                    let flag = i64::from(
                        double_days.contains(&iso_weekday(d))
                            && double.is_some_and(|x| s - base == hm(x)),
                    );
                    [s, s + duration, flag as f64]
                })
                .collect();
            out.push((
                "vortex".to_string(),
                v.get("event").and_then(Value::as_str).map(str::to_string),
                ranges,
            ));
        }
        for (uid, key, restricted) in [
            ("world_boss", "world_boss", false),
            ("kristallon", "kristallon_apotheosis", true),
        ] {
            let Some(p) = self.big.get(key).filter(|p| p.is_object()) else {
                continue;
            };
            let days_allowed: Vec<i64> = if restricted {
                p["days"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_i64)
                    .collect()
            } else {
                Vec::new()
            };
            let windows: Vec<(f64, f64)> = p["windows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|w| Some((hm(w.get(0)?.as_str()?), hm(w.get(1)?.as_str()?))))
                .collect();
            let mut ranges = Vec::new();
            for d in days(a, b) {
                if !days_allowed.is_empty() && !days_allowed.contains(&weekday(d)) {
                    continue;
                }
                let base = ts(day_start(d));
                for (x, y) in &windows {
                    if base + x < b && base + y > a {
                        ranges.push([base + x, base + y, 0.0]);
                    }
                }
            }
            out.push((
                uid.to_string(),
                p.get("event").and_then(Value::as_str).map(str::to_string),
                ranges,
            ));
        }
        if let Some(m) = self.big.get("mimesis").filter(|m| m.is_object()) {
            let duration = secs(m.get("duration_sec"), 2700.0);
            let entry = secs(m.get("entry_sec"), 300.0);
            let times: Vec<f64> = m["hours"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .map(|h| h * 3600.0)
                .collect();
            let ranges: Vec<[f64; 3]> = starts(a, b, &times, &[], duration)
                .into_iter()
                .map(|(s, _)| [s, s + duration, s + entry])
                .collect();
            out.push((
                "mimesis".to_string(),
                m.get("event").and_then(Value::as_str).map(str::to_string),
                ranges,
            ));
        }
        if let Some(u) = self.ex.get("title_hunt").filter(|u| u.is_object()) {
            let hours: Vec<(f64, f64)> = u["hours"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|h| Some((h.get(0)?.as_f64()?, h.get(1)?.as_f64()?)))
                .collect();
            let ranges: Vec<[f64; 3]> = daily(a, b, &hours)
                .into_iter()
                .map(|(s, e)| [s, e, 0.0])
                .collect();
            out.push((
                "title_hunt".to_string(),
                Some(
                    u.get("event")
                        .and_then(Value::as_str)
                        .unwrap_or("title_hunt")
                        .to_string(),
                ),
                ranges,
            ));
        }
        out.iter()
            .map(|(uid, event, ranges)| {
                let ranges: Vec<[f64; 3]> = ranges
                    .iter()
                    .filter(|[s, e, _]| *e > a && *s < b)
                    .cloned()
                    .collect();
                (uid.clone(), event.clone(), ranges)
            })
            .collect()
    }

    /// `schedule`: `[start, bit)` -> `{key: {ranges, enabled, sessions}}`.
    pub fn schedule(
        &self,
        cal: &EventCalendar,
        start: f64,
        bit: f64,
        always_open: bool,
        statuses: &Map<String, Value>,
    ) -> Map<String, Value> {
        let a = dt(start);
        let b = dt(bit);
        let keys = cal.event_keys();
        let mut out: Map<String, Value> = Map::new();
        for k in &keys {
            let iv: Vec<Value> = cal
                .intervals(k, a, b)
                .into_iter()
                .map(|(s, e)| json!([ts(s), ts(e)]))
                .collect();
            let enabled: Vec<Value> = match statuses.get(k).and_then(Value::as_str) {
                Some("on") => vec![json!([start, bit])],
                Some("off") => Vec::new(),
                _ => iv.clone(),
            };
            out.insert(
                k.clone(),
                json!({"ranges": iv, "enabled": enabled, "sessions": []}),
            );
        }
        for k in &keys {
            let Some(e) = cal.event(k) else { continue };
            let raw = sections(&e.data);
            let mut sessions = Vec::new();
            let mut n = 0usize;
            for (section, index) in raw {
                if let Some(parsed) = e.sections.get(index) {
                    let iv: Vec<[f64; 2]> = cal
                        .section_intervals(parsed, a, b, always_open)
                        .into_iter()
                        .map(|(s, e)| [ts(s), ts(e)])
                        .collect();
                    let flag_iv: Vec<[f64; 3]> = iv.iter().map(|[s, e]| [*s, *e, 0.0]).collect();
                    let active: Vec<[f64; 2]> = out[k]["enabled"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| Some([r.get(0)?.as_f64()?, r.get(1)?.as_f64()?]))
                        .collect();
                    let kind = if section.get("alien_spawns").is_some() {
                        "alien"
                    } else if section.get("boxes").is_some() {
                        "box"
                    } else {
                        "map"
                    };
                    let maps = section.get("maps").cloned().unwrap_or(json!([]));
                    sessions.push(json!({"uid": format!("map_{n}"), "type": kind,
                                         "maps": maps, "ranges": cut(&flag_iv, &active)}));
                    n += 1;
                }
            }
            for (uid, event, ranges) in self.sessions(start, bit) {
                if event.as_deref() != Some(k.as_str()) {
                    continue;
                }
                let iv: Vec<[f64; 3]> = if always_open {
                    vec![[start, bit, 0.0]]
                } else {
                    ranges
                };
                let active: Vec<[f64; 2]> = out[k]["enabled"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|r| Some([r.get(0)?.as_f64()?, r.get(1)?.as_f64()?]))
                    .collect();
                sessions.push(json!({"uid": uid, "type": "session", "maps": [],
                                     "ranges": cut(&iv, &active)}));
            }
            out[k]["sessions"] = Value::Array(sessions);
        }
        out
    }

    /// `next_`: the event's current or next interval `[start, end]` within `day` days.
    pub fn next(&self, cal: &EventCalendar, key: &str, now: f64, day: i64) -> Option<Vec<f64>> {
        let a = dt(now);
        let iv = cal.intervals(key, a, a + TimeDelta::days(day));
        iv.first().map(|(s, e)| vec![ts(*s), ts(*e)])
    }
}

/// The event's map sections (raw values) with their index in the parsed sections.
fn sections(e: &Map<String, Value>) -> Vec<(&Value, usize)> {
    let mut raw = Vec::new();
    if let Some(m) = e.get("map").filter(|m| m.is_object()) {
        raw.push(m);
    }
    raw.extend(
        e.get("map_extra")
            .and_then(Value::as_array)
            .into_iter()
            .flatten(),
    );
    raw.into_iter()
        .enumerate()
        .filter(|(_, s)| s.get("hours").is_some() || s.get("periods").is_some())
        .map(|(i, s)| (s, i))
        .collect()
}
