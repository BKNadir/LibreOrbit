//! Return of Hero's Battle Pass (`return_pass.py`), outside its event: the action request answers result 0 and the
//! five others stay silent, as the fork does. The open pass comes next.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct ReturnPass {
    /// `tickets.json`'s `return_pass` (the calendar's event and the result's special id).
    d: Value,
}

impl ReturnPass {
    pub fn load(data: &GameData) -> Result<ReturnPass, String> {
        let d = data
            .raw("tickets.json")
            .map_err(|e| format!("tickets.json: {e}"))?["return_pass"]
            .clone();
        Ok(ReturnPass { d })
    }

    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        p: &mut Profile,
        cal: &EventCalendar,
        now: f64,
    ) -> Option<Vec<Msg>> {
        let _ = p;
        if !name.starts_with("RecallBattlePass") {
            return None;
        }
        let event = self.d["calendar"].as_str().unwrap_or("");
        if cal.is_active(event, now) {
            return None;
        }
        if name == "RecallBattlePassActionRequest" {
            let rid = f.get("requestId").and_then(Value::as_i64).unwrap_or(0);
            let special = f.get("specialId").and_then(Value::as_i64).unwrap_or(0);
            return Some(vec![(
                "RecallBattlePassActionResultCommand".to_string(),
                json!({"requestId": rid, "specialId": special, "result": 0}),
            )]);
        }
        Some(Vec::new())
    }
}
