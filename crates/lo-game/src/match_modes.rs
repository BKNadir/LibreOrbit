//! Team Deathmatch and Sector Control (`team_deathmatch.py`, `sector_control.py`), the simple answers while the modes
//! run: an unknown match for TDM, a level outside the brackets, and the quiet draft/exit requests.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use lo_core::GameData;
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
                // the lobby's first window and the queue rows need the bots' matches (bot/modes.py): not ported
                "TeamDeathMatchOverviewInitRequest" | "TeamDeathMatchLeaveQueueRequest" => None,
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
            // the lobby's rows need the bots' matches (bot/modes.py): not ported
            "SectorControlMatchOverviewRequest" | "SectorControlMatchLeaveQueueRequest" => None,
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
