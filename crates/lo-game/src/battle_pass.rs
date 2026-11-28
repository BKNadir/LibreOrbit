//! Battle Pass (`battle_pass.py`), first part: without a running pass the three requests answer nothing, and the
//! filter is only stored when a pass exists. The login windows (`login_msgs`) drop the recorded messages when no
//! event with a pass is open; the pass itself (quests, rewards, key exchange) comes next.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use chrono::Datelike;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct BattlePass {
    /// `tickets.json`'s `battle_pass` (the event passes and the key exchange).
    d: Value,
}

impl BattlePass {
    pub fn load(data: &GameData) -> Result<BattlePass, String> {
        let d = data
            .raw("tickets.json")
            .map_err(|e| format!("tickets.json: {e}"))?;
        Ok(BattlePass {
            d: d["battle_pass"].clone(),
        })
    }

    /// `event_key`: the open event that has a pass, with its period's year (`'halloween-2026'`).
    pub fn event_key(&self, cal: &EventCalendar, now: f64) -> Option<String> {
        for k in cal.active(now) {
            let has_pass = self.d["passes"].get(&k).is_some();
            let kind = cal
                .event(&k)
                .is_some_and(|e| e.kinds().iter().any(|x| x == "BattlePass"));
            if !has_pass || !kind {
                continue;
            }
            let year = cal
                .period(&k, now)
                .and_then(|(a, _)| lo_core::pytime::from_timestamp(a))
                .map_or_else(
                    || lo_core::pytime::from_timestamp(now).map(|d| d.year()),
                    |d| Some(d.year()),
                );
            return Some(match year {
                Some(y) => format!("{k}-{y}"),
                None => k,
            });
        }
        None
    }

    /// `login_msgs`: the Objectives window's data while a pass runs, none when no event with a pass is open.
    /// `None`: the pass windows are not ported yet, keep the recording (a saved running pass or an open event).
    pub fn login_msgs(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Option<Vec<Msg>> {
        // `BattlePass.st`: the login creates the section even when no pass starts (`setdefault`)
        if p.d.get("battle_pass").is_none() {
            p.d["battle_pass"] = json!({});
        }
        let running = p.d["battle_pass"]
            .as_object()
            .is_some_and(|s| s.get("period").is_some_and(|v| !v.is_null()));
        if running || self.event_key(cal, now).is_some() {
            return None;
        }
        Some(Vec::new())
    }

    /// `handle`: `BattlePassCollectRequest`, `BattlePassKeyExchangeRequest`, `BattlePassSetFilterRequest`.
    /// With no `battle_pass` in the profile the fork answers nothing and writes nothing; otherwise the pass is not
    /// ported yet (`None`).
    pub fn handle(&self, name: &str, f: &Value, p: &mut Profile) -> Option<Vec<Msg>> {
        let _ = f;
        if !matches!(
            name,
            "BattlePassCollectRequest"
                | "BattlePassKeyExchangeRequest"
                | "BattlePassSetFilterRequest"
        ) {
            return None;
        }
        // `p.d.get('battle_pass')` is false for a missing or empty section (the login creates `{}`)
        if !p
            .d
            .get("battle_pass")
            .and_then(Value::as_object)
            .is_some_and(|s| !s.is_empty())
        {
            return Some(Vec::new());
        }
        None
    }
}
