//! Event end (`event_end.py`): the currencies left over when an event ends become honor, the event CPUs and the
//! delayed cleanup (Byte Remnant) are removed and the Frozen Labyrinth title is given.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::items::ItemData;
use crate::ranks;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

/// A conversion row: the history text, the loot rates and the honor cap.
#[derive(Clone)]
struct Row {
    text: String,
    rates: Vec<(String, i64)>,
    cap: Option<i64>,
}

pub struct EventEnd {
    /// event -> the conversion rows.
    convert: Vec<(String, Vec<Row>)>,
    /// event -> the CPUs removed when it ends.
    remove: Vec<(String, Vec<String>)>,
    /// event -> (seconds after the end, the resources deleted).
    late: Vec<(String, i64, Vec<String>)>,
    /// event -> the title given to the top 10.
    titles: Vec<(String, String)>,
    /// `events.json` (the events' names).
    events: Map<String, Value>,
}

impl EventEnd {
    pub fn load(data: &GameData) -> Result<EventEnd, String> {
        let gates = data
            .raw("event_gates.json")
            .map_err(|e| format!("event_gates.json: {e}"))?;
        let events = data
            .raw("events.json")
            .map_err(|e| format!("events.json: {e}"))?;
        let events = events["events"].as_object().cloned().unwrap_or_default();
        let mut convert: Vec<(String, Vec<Row>)> = vec![
            (
                "halloween".to_string(),
                vec![Row {
                    text: "history_msg_event_halloweenoct2020_honor_converted".into(),
                    rates: vec![
                        ("resource_collectable_candy-corn".into(), 1),
                        ("resource_collectable_golden-candy-corn".into(), 20_000),
                    ],
                    cap: None,
                }],
            ),
            (
                "empyrian".to_string(),
                vec![Row {
                    text: "history_msg_event_luminium_honor_converted".into(),
                    rates: vec![("resource_collectable_luminium".into(), 1)],
                    cap: Some(10_000),
                }],
            ),
            (
                "immortal_union".to_string(),
                vec![Row {
                    text: "history_msg_event_valentine_honor_converted".into(),
                    rates: vec![
                        ("resource_collectable_styxus-shard".into(), 1),
                        ("resource_collectable_charopos-shard".into(), 1),
                    ],
                    cap: None,
                }],
            ),
        ];
        let mut remove: Vec<(String, Vec<String>)> = Vec::new();
        for (loot, c) in gates["cpu"].as_object().into_iter().flatten() {
            let ev = c["event"].as_str().unwrap_or("").to_string();
            if let Some(e) = remove.iter_mut().find(|(k, _)| *k == ev) {
                e.1.push(loot.clone());
            } else {
                remove.push((ev.clone(), vec![loot.clone()]));
            }
            if !convert.iter().any(|(k, _)| *k == ev) {
                convert.push((ev, Vec::new()));
            }
        }
        let titles = vec![(
            "labyrinth".to_string(),
            "title_frozenLabyrinth-marksman".to_string(),
        )];
        if !convert.iter().any(|(k, _)| k == "labyrinth") {
            convert.push(("labyrinth".to_string(), Vec::new()));
        }
        let bkp = Row {
            text: "history_msg_event_battle_pass_key_honor_converted".into(),
            rates: vec![("resource_battle-pass-key".into(), 5_000)],
            cap: None,
        };
        let mut keys: Vec<String> = events
            .iter()
            .filter(|(_, e)| {
                e["kinds"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|k| k.as_str() == Some("BattlePass")))
            })
            .map(|(k, _)| k.clone())
            .collect();
        keys.sort();
        for k in keys {
            if let Some(e) = convert.iter_mut().find(|(x, _)| *x == k) {
                e.1.push(Row {
                    text: bkp.text.clone(),
                    rates: bkp.rates.clone(),
                    cap: bkp.cap,
                });
            }
        }
        Ok(EventEnd {
            convert,
            remove,
            late: vec![(
                "mimesis_mutiny".to_string(),
                24 * 3600,
                vec!["resource_collectable_byte-remnant".to_string()],
            )],
            titles,
            events,
        })
    }

    fn name(&self, ev: &str) -> String {
        self.events[ev]["name"].as_str().unwrap_or(ev).to_string()
    }

    /// `delayed`: the resources deleted some time after the event ended.
    fn delayed(
        &self,
        p: &mut Profile,
        cal: &EventCalendar,
        items: &ItemData,
        resource: &mut dyn FnMut(&mut Profile, &str, i64, i64) -> Vec<Msg>,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let mut msgs = Vec::new();
        for (ev, wait, loots) in &self.late {
            if cal.is_active(ev, now) {
                let end = cal.period(ev, now).map_or(now, |(_, b)| b);
                let cur = p.d["event_cleanup"].get(ev).and_then(Value::as_f64);
                if cur != Some(end) {
                    if p.d
                        .get("event_cleanup")
                        .and_then(Value::as_object)
                        .is_none()
                    {
                        p.d["event_cleanup"] = json!({});
                    }
                    p.d["event_cleanup"][ev.as_str()] = json!(end);
                    p.mark_dirty();
                }
            } else if let Some(end) = p.d["event_cleanup"].get(ev).and_then(Value::as_f64)
                && now >= end + *wait as f64
            {
                for loot in loots {
                    let n = p.resource(loot) as i64;
                    if n > 0 {
                        ranks::add_resource(items, p, loot, -n);
                        msgs.extend(resource(p, loot, 0, -n));
                        log(&format!(
                            "   {} ended: {loot} x{n} deleted after {} hours",
                            self.name(ev),
                            wait / 3600
                        ));
                    }
                }
                if let Some(o) = p.d["event_cleanup"].as_object_mut() {
                    o.shift_remove(ev);
                }
                p.mark_dirty();
            }
        }
        msgs
    }

    /// `tick`: the conversions and cleanups of the events that ended.
    pub fn tick(
        &self,
        p: &mut Profile,
        cal: &EventCalendar,
        items: &ItemData,
        resource: &mut dyn FnMut(&mut Profile, &str, i64, i64) -> Vec<Msg>,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let mut msgs = self.delayed(p, cal, items, resource, now, log);
        if p.d.get("event_end").and_then(Value::as_object).is_none() {
            p.d["event_end"] = json!({});
        }
        let events = self.convert.clone();
        for (ev, rows) in events {
            let start = if cal.is_active(&ev, now) {
                cal.period(&ev, now).map(|(a, _)| a)
            } else {
                None
            };
            let stored =
                p.d.get("event_end")
                    .and_then(|e| e.get(ev.as_str()))
                    .and_then(Value::as_f64);
            if let Some(start) = start
                && let Some(stored) = stored
                && stored != start
            {
                if cal.period(&ev, stored).is_none() {
                    p.d["event_end"][ev.as_str()] = json!(start);
                    p.mark_dirty();
                    continue;
                }
            } else if cal.is_active(&ev, now) {
                if stored.is_none() {
                    let start = start.unwrap_or(now);
                    p.d["event_end"][ev.as_str()] = json!(start);
                    p.mark_dirty();
                }
                continue;
            }
            if stored.is_none() {
                continue;
            }
            for row in &rows {
                let held: Vec<(String, i64)> = row
                    .rates
                    .iter()
                    .map(|(loot, _)| (loot.clone(), p.resource(loot) as i64))
                    .collect();
                let mut hon: i64 = held
                    .iter()
                    .filter(|(_, n)| *n > 0)
                    .map(|(loot, n)| {
                        n * row
                            .rates
                            .iter()
                            .find(|(l, _)| l == loot)
                            .map_or(0, |(_, r)| *r)
                    })
                    .sum();
                if hon == 0 {
                    continue;
                }
                if let Some(cap) = row.cap {
                    hon = hon.min(cap);
                }
                for (loot, n) in &held {
                    if *n > 0 {
                        ranks::add_resource(items, p, loot, -*n);
                        msgs.extend(resource(p, loot, 0, -*n));
                    }
                }
                let total = p.d["pilot"]
                    .get("honourPoints")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as i64
                    + hon;
                p.d["pilot"]["honourPoints"] = json!(total);
                p.mark_dirty();
                msgs.push((
                    "LegacyModule".to_string(),
                    json!({"message": format!("0|LM|ST|HON|{hon}|{total}")}),
                ));
                ranks::note(p, &row.text, "", hon, None);
                let shown: Vec<(String, i64)> =
                    held.iter().filter(|(_, n)| *n > 0).cloned().collect();
                log(&format!(
                    "   {} ended: {} -> {hon} honor",
                    self.name(&ev),
                    py_map(&shown)
                ));
            }
            if let Some((_, loots)) = self.remove.iter().find(|(k, _)| *k == ev) {
                for loot in loots {
                    let n = p.ammo(loot) as i64;
                    if n > 0 {
                        if let Some(a) = p.d["ammunition"].as_object_mut() {
                            a.shift_remove(loot);
                        }
                        p.mark_dirty();
                        msgs.extend(resource(p, loot, 0, -n));
                        log(&format!("   {} ended: {loot} x{n} deleted", self.name(&ev)));
                    }
                }
            }
            if let Some((_, title)) = self.titles.iter().find(|(k, _)| *k == ev) {
                let score = p.d["labyrinth"]
                    .get("hunts")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if score > 0.0 {
                    ranks::grant_title(p, title);
                    log(&format!("   {} ended: title {title}", self.name(&ev)));
                }
            }
            if let Some(o) = p.d["event_end"].as_object_mut() {
                o.shift_remove(&ev);
            }
            p.mark_dirty();
        }
        msgs
    }
}

/// `{loot: count}` in Python's repr (the log line's dict).
fn py_map(rows: &[(String, i64)]) -> String {
    let parts: Vec<String> = rows
        .iter()
        .map(|(l, n)| format!("'{}': {n}", l.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    format!("{{{}}}", parts.join(", "))
}
