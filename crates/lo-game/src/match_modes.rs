//! Team Deathmatch and Sector Control (`team_deathmatch.py`, `sector_control.py`), the simple answers while the modes
//! run: an unknown match for TDM, a level outside the brackets, and the quiet draft/exit requests.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct MatchModes {
    /// `extra_events.json`.
    d: Value,
}

impl MatchModes {
    pub fn load(data: &GameData) -> Result<MatchModes, String> {
        let d = data
            .raw("extra_events.json")
            .map_err(|e| format!("extra_events.json: {e}"))?;
        Ok(MatchModes { d })
    }

    fn bracket(&self, key: &str, level: i64) -> bool {
        self.d[key]["brackets"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|b| {
                b["min_level"].as_i64().unwrap_or(0) <= level
                    && level <= b["max_level"].as_i64().unwrap_or(0)
            })
    }

    /// `bracket(level) or D['brackets'][0]`: the band's rows (`map`, `min_level`, `max_level`).
    fn band(&self, key: &str, level: i64) -> &Value {
        let arr = self.d[key]["brackets"].as_array().expect("brackets");
        arr.iter()
            .find(|b| {
                b["min_level"].as_i64().unwrap_or(0) <= level
                    && level <= b["max_level"].as_i64().unwrap_or(0)
            })
            .unwrap_or(&arr[0])
    }

    fn level(p: &Profile) -> i64 {
        p.d["pilot"]
            .get("level")
            .and_then(Value::as_i64)
            .unwrap_or(1)
    }

    fn company(p: &Profile) -> i64 {
        p.d["pilot"]
            .get("factionId")
            .and_then(Value::as_i64)
            .filter(|c| *c != 0)
            .unwrap_or(1)
    }

    fn ints(v: &Value) -> Vec<i64> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect()
    }

    /// `team_deathmatch.state` + `sim` without bot players: the period's scores and the matches' empty standbys.
    fn tdm_state(&self, cal: &EventCalendar, p: &mut Profile, now: f64) {
        let key = cal
            .is_active("team_deathmatch", now)
            .then(|| {
                cal.period("team_deathmatch", now)
                    .and_then(|(a, _)| lo_core::pytime::from_timestamp(a))
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .or_else(|| {
                        lo_core::pytime::from_timestamp(now).map(|d| d.format("%Y").to_string())
                    })
            })
            .flatten();
        if p.d.get("tdm").is_none() {
            p.d["tdm"] = json!({});
        }
        if let Some(key) = key {
            if p.d["tdm"].get("period").and_then(Value::as_str) != Some(key.as_str()) {
                p.d["tdm"]["period"] = json!(key);
                p.d["tdm"]["overall"] = json!({"1": 0, "2": 0, "3": 0});
                p.d["tdm"]["matches"] = json!({});
                p.d["tdm"]["settled"] = Value::Null;
                p.mark_dirty();
            }
        }
        if p.d["tdm"].get("overall").is_none() {
            p.d["tdm"]["overall"] = json!({"1": 0, "2": 0, "3": 0});
        }
        if p.d["tdm"].get("matches").is_none() {
            p.d["tdm"]["matches"] = json!({});
        }
        for b in self.d["team_deathmatch"]["brackets"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let map = b["map"].as_i64().unwrap_or(0);
            for mid in 1..=3 {
                let k = format!("{map}_{mid}");
                if p.d["tdm"]["matches"].get(k.as_str()).is_none() {
                    p.d["tdm"]["matches"][k.as_str()] = json!({});
                }
                p.d["tdm"]["matches"][k.as_str()]["state"] = json!(0);
                p.d["tdm"]["matches"][k.as_str()]["queue"] = json!([0, 0]);
            }
        }
    }

    /// `team_deathmatch.overview`: the lobby's rows (no queue, no match, no bot players).
    fn tdm_overview(&self, cal: &EventCalendar, p: &mut Profile, now: f64, init: bool) -> Msg {
        self.tdm_state(cal, p, now);
        let b = self.band("team_deathmatch", Self::level(p));
        let company = Self::company(p);
        let team_max = self.d["team_deathmatch"]["team_max"].as_i64().unwrap_or(0);
        let map = b["map"].as_i64().unwrap_or(0);
        let mut rows = Vec::new();
        for (mid, pair) in [(1_i64, [1_i64, 2]), (2, [2, 3]), (3, [1, 3])] {
            let Some(side) = pair.iter().position(|c| *c == company) else {
                continue;
            };
            let opp = pair[1 - side];
            let m = &p.d["tdm"]["matches"][format!("{map}_{mid}")];
            let state = m["state"].as_i64().unwrap_or(0);
            let running = state == 1;
            let queue = Self::ints(&m["queue"]);
            let size = if running {
                Self::ints(&m["size"])
            } else {
                queue.clone()
            };
            let pts = if running {
                Self::ints(&m["points"])
            } else {
                vec![0, 0]
            };
            let get = |v: &[i64], i: usize| v.get(i).copied().unwrap_or(0);
            rows.push(json!({
                "_": "TeamDeathMatchOverviewModule", "matchId": mid,
                "opponent": {"_": "FactionModule", "faction": opp},
                "matchState": state,
                "playersInOwnTeam": get(&size, side),
                "maxPlayerPerTeam": team_max,
                "pointsOfOwnTeam": get(&pts, side),
                "pointsOfOpponentTeam": get(&pts, 1 - side),
                "playersInQueue": if running { 0 } else { queue.iter().sum::<i64>() },
            }));
        }
        (
            if init {
                "TeamDeathMatchOverviewInitCommand"
            } else {
                "TeamDeathMatchOverviewCommand"
            }
            .to_string(),
            json!({"minLevel": b["min_level"], "maxLevel": b["max_level"],
                   "queuedForMatch": -1, "overviewModules": rows}),
        )
    }

    /// `sector_control.state` + `sim` without bot players: the band's matches' empty standbys.
    fn sc_state(&self, p: &mut Profile) {
        if p.d.get("sc").is_none() {
            p.d["sc"] = json!({});
        }
        if p.d["sc"].get("matches").is_none() {
            p.d["sc"]["matches"] = json!({});
        }
        let map = self.band("sector_control", Self::level(p))["map"]
            .as_i64()
            .unwrap_or(0);
        let n = self.d["sector_control"]["matches"].as_i64().unwrap_or(0);
        for mid in 1..=n {
            let k = format!("{map}_{mid}");
            if p.d["sc"]["matches"].get(k.as_str()).is_none() {
                p.d["sc"]["matches"][k.as_str()] = json!({});
            }
            p.d["sc"]["matches"][k.as_str()]["state"] = json!(0);
            p.d["sc"]["matches"][k.as_str()]["queue"] = json!([0, 0, 0]);
        }
    }

    /// `sector_control.overview`: the lobby's rows (no queue, no match, no bot players).
    fn sc_overview(&self, p: &mut Profile) -> Msg {
        self.sc_state(p);
        let b = self.band("sector_control", Self::level(p));
        let company = Self::company(p);
        let side = (company - 1).max(0) as usize;
        let sc = &self.d["sector_control"];
        let team_max = sc["team_max"].as_i64().unwrap_or(0);
        let tickets = sc["tickets"].as_i64().unwrap_or(0);
        let map = b["map"].as_i64().unwrap_or(0);
        let n = sc["matches"].as_i64().unwrap_or(0);
        let mut rows = Vec::new();
        for mid in 1..=n {
            let m = &p.d["sc"]["matches"][format!("{map}_{mid}")];
            let state = m["state"].as_i64().unwrap_or(0);
            let running = state == 1;
            let queue = Self::ints(&m["queue"]);
            let players = Self::ints(&m["players"]);
            let left = Self::ints(&m["tickets"]);
            let get = |v: &[i64]| v.get(side).copied().unwrap_or(0);
            rows.push(json!({
                "_": "SectorControlMatchOverviewModule", "matchId": mid,
                "matchState": state,
                "playersOfOwnFaction": if running { get(&players) } else { get(&queue) },
                "maxPlayerPerFaction": team_max,
                "remainingTickets": if running { get(&left) } else { tickets },
                "totalTickets": tickets,
                "playersInQueue": if running { 0 } else { queue.iter().sum::<i64>() },
            }));
        }
        (
            "SectorControlMatchOverviewCommand".to_string(),
            json!({"minLevel": b["min_level"], "maxLevel": b["max_level"],
                   "minPlayersPerTeam": sc["team_min"], "queuedForMatch": -1,
                   "overviewModules": rows}),
        )
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "TeamDeathMatchDetailRequest"
                | "TeamDeathMatchJoinRequest"
                | "TeamDeathMatchOverviewInitRequest"
                | "TeamDeathMatchLeaveQueueRequest"
                | "TeamDeathMatchDraftConfirmationRequest"
                | "TeamDeathMatchExitRequest"
                | "SectorControlMatchOverviewRequest"
                | "SectorControlMatchDetailRequest"
                | "SectorControlMatchJoinRequest"
                | "SectorControlMatchLeaveQueueRequest"
                | "SectorControlDraftConfirmationRequest"
                | "SectorControlMatchExitRequest"
        )
    }

    pub fn handle(
        &self,
        name: &str,
        cal: &EventCalendar,
        p: &mut Profile,
        f: &Value,
        now: f64,
    ) -> Option<Vec<Msg>> {
        let level = p.d["pilot"]
            .get("level")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        if name.starts_with("TeamDeathMatch") {
            if !cal.is_active("team_deathmatch", now) {
                if name == "TeamDeathMatchExitRequest" {
                    return Some(Vec::new());
                }
                return Some(vec![(
                    "TeamDeathMatchErrorCommand".to_string(),
                    json!({"errorType": 3}),
                )]);
            }
            return match name {
                "TeamDeathMatchOverviewInitRequest" => Some(vec![
                    self.tdm_overview(cal, p, now, true),
                    self.tdm_overview(cal, p, now, false),
                ]),
                "TeamDeathMatchLeaveQueueRequest" => {
                    Some(vec![self.tdm_overview(cal, p, now, false)])
                }
                "TeamDeathMatchDetailRequest" => {
                    let mid = f.get("matchId").and_then(Value::as_i64).unwrap_or(-1);
                    if !(1..=3).contains(&mid) {
                        Some(vec![(
                            "TeamDeathMatchErrorCommand".to_string(),
                            json!({"errorType": 2}),
                        )])
                    } else {
                        None
                    }
                }
                "TeamDeathMatchJoinRequest" => {
                    if !self.bracket("team_deathmatch", level) {
                        Some(vec![(
                            "TeamDeathMatchErrorCommand".to_string(),
                            json!({"errorType": 0}),
                        )])
                    } else {
                        None
                    }
                }
                // no queue and no match: the draft and the exit answer nothing
                "TeamDeathMatchDraftConfirmationRequest" | "TeamDeathMatchExitRequest" => {
                    Some(Vec::new())
                }
                _ => None,
            };
        }
        if !cal.is_active("sector_control", now) {
            if name == "SectorControlMatchOverviewRequest" {
                return Some(vec![(
                    "SectorControlMatchOverviewCommand".to_string(),
                    json!({"minLevel": 0, "maxLevel": 0, "minPlayersPerTeam": 0,
                           "queuedForMatch": -1, "overviewModules": []}),
                )]);
            }
            return Some(Vec::new());
        }
        match name {
            "SectorControlMatchOverviewRequest" => Some(vec![self.sc_overview(p)]),
            "SectorControlMatchLeaveQueueRequest" => Some(vec![self.sc_overview(p)]),
            // an unknown match: nothing to show
            "SectorControlMatchDetailRequest" => Some(Vec::new()),
            "SectorControlMatchJoinRequest" => {
                if !self.bracket("sector_control", level) {
                    Some(vec![(
                        "SectorControlErrorCommand".to_string(),
                        json!({"errorType": 0}),
                    )])
                } else {
                    None
                }
            }
            "SectorControlDraftConfirmationRequest" | "SectorControlMatchExitRequest" => {
                Some(Vec::new())
            }
            _ => None,
        }
    }
}
