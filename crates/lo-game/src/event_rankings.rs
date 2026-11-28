//! The Rankings window's Events page (`RankingsEventsInfoRequest`): Title Frenzy (rankType 3, `title_hunt.py`) and
//! the World Boss (0 today, 1 yesterday, 2 the event, `world_boss.py`).

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

pub struct EventRankings {
    /// `major_content.json`'s `world_boss` (the virtual ranks).
    boss: Value,
    /// `extra_events.json`'s `title_hunt` (the entries shown).
    title: Value,
}

impl EventRankings {
    pub fn load(data: &GameData) -> Result<EventRankings, String> {
        let boss = data
            .raw("major_content.json")
            .map_err(|e| format!("major_content.json: {e}"))?["world_boss"]
            .clone();
        let title = data
            .raw("extra_events.json")
            .map_err(|e| format!("extra_events.json: {e}"))?["title_hunt"]
            .clone();
        Ok(EventRankings { boss, title })
    }

    fn day(now: f64, back: i64) -> String {
        lo_core::pytime::localtime(now as i64)
            .map(|t| {
                (t.at.date() - chrono::Duration::days(back))
                    .format("%Y-%m-%d")
                    .to_string()
            })
            .unwrap_or_default()
    }

    /// `ranking_cmd`: the World Boss row (today, yesterday or the event).
    fn boss_cmd(&self, p: &mut Profile, cal: &EventCalendar, kind: i64, now: f64) -> Msg {
        let row =
            p.d.get("world_boss")
                .and_then(|st| {
                    if kind == 2 {
                        st.get("event").cloned()
                    } else {
                        st.get("days")
                            .and_then(|d| d.get(Self::day(now, kind)))
                            .cloned()
                    }
                })
                .unwrap_or_else(|| json!({}));
        let me = row
            .get("damage")
            .and_then(Value::as_f64)
            .filter(|v| *v != 0.0)
            .map(|dmg| {
                let last_rank = self.boss["virtual_rank"]
                    .as_array()
                    .and_then(|a| a.last())
                    .and_then(|r| r[1].as_i64())
                    .unwrap_or(51);
                json!({
                    "_": "WorldBossRankingInfoModule",
                    "username": p.d["pilot"].get("userName").cloned().unwrap_or(json!("")),
                    "score": (dmg as i64).min(i32::MAX as i64),
                    "rank": row.get("order").and_then(Value::as_f64).map(|v| v as i64).unwrap_or(last_rank),
                    "timeTaken": row.get("sec").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                })
            });
        let event = self.boss["event"].as_str().unwrap_or("world_boss");
        let list: Vec<Value> = me.iter().cloned().collect();
        (
            "WorldBossRankingInfoCommand".to_string(),
            json!({
                "isActive": cal.is_active(event, now),
                "titleStr": "",
                "myRank": me,
                "prevRank": null,
                "nextRank": null,
                "rankingInfoList": list,
            }),
        )
    }

    /// `held_minutes`: the minutes a Prestige title has been held.
    fn held_minutes(st: &Map<String, Value>, now: f64) -> f64 {
        st.get("titles")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, t)| t.get("owner").and_then(Value::as_str) == Some("player"))
            .map(|(_, t)| (now - t.get("start").and_then(Value::as_f64).unwrap_or(now)).max(0.0))
            .sum::<f64>()
            / 60.0
    }

    /// `ranking_cmd`: Title Frenzy, the player, the other players (none in single player) and the virtual rivals.
    fn title_cmd(&self, p: &mut Profile, cal: &EventCalendar, now: f64) -> Msg {
        let st =
            p.d.get("title_hunt")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
        let points = st.get("points").and_then(Value::as_f64).unwrap_or(0.0);
        let mut rows: Vec<(String, f64, bool)> = vec![(
            p.d["pilot"]
                .get("userName")
                .cloned()
                .unwrap_or(json!(""))
                .as_str()
                .unwrap_or("")
                .to_string(),
            points + Self::held_minutes(&st, now),
            true,
        )];
        for (name, s) in st
            .get("rivals")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            rows.push((name.clone(), s.as_f64().unwrap_or(0.0), false));
        }
        rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let module = |i: i64| -> Value {
            if i < 0 || i as usize >= rows.len() {
                return Value::Null;
            }
            let (name, v, _) = &rows[i as usize];
            json!({
                "_": "TitleFrenzyRankingInfoModule",
                "username": name,
                "score": (v * 10.0).round_ties_even() / 10.0,
                "rank": i + 1,
            })
        };
        let me = rows.iter().position(|r| r.2).unwrap_or(0) as i64;
        let entries = self.title["entries"].as_i64().unwrap_or(10) as usize;
        let list: Vec<Value> = (0..(rows.len().min(entries) as i64)).map(module).collect();
        let active: Vec<String> = cal.active(now).into_iter().collect();
        let enabled =
            active.iter().any(|e| e == "title_hunt") && active.iter().any(|e| e == "hitac");
        (
            "TitleFrenzyRankingInfoCommand".to_string(),
            json!({
                "isActive": enabled,
                "myRank": module(me),
                "prevRank": module(me - 1),
                "nextRank": module(me + 1),
                "rankingInfoList": list,
            }),
        )
    }

    /// `handle`: the Events page (rankType 3 Title Frenzy, 0-2 World Boss).
    pub fn handle(&self, p: &mut Profile, cal: &EventCalendar, f: &Value, now: f64) -> Vec<Msg> {
        let kind = f.get("rankType").and_then(Value::as_i64).unwrap_or(0);
        match kind {
            3 => vec![self.title_cmd(p, cal, now)],
            0..=2 => vec![self.boss_cmd(p, cal, kind, now)],
            _ => Vec::new(),
        }
    }
}
