//! Event requests outside their events: the Galactic Strife reward content stays silent, and the Hitac lottery's
//! info request answers its (empty) history and capsule count.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct EventRequests {
    /// `extra_events.json` (the two events' names).
    d: Value,
}

impl EventRequests {
    pub fn load(data: &GameData) -> Result<EventRequests, String> {
        let d = data
            .raw("extra_events.json")
            .map_err(|e| format!("extra_events.json: {e}"))?;
        Ok(EventRequests { d })
    }

    /// `handle`: `RewardContentRequest` and `LotteryRequest`; `None` means the event is open and it is not ported.
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        p: &mut Profile,
        cal: &EventCalendar,
        now: f64,
    ) -> Option<Vec<Msg>> {
        match name {
            "RewardContentRequest" => {
                let event = self.d["galactic_strife"]["event"]
                    .as_str()
                    .unwrap_or("galactic_strife");
                if cal.is_active(event, now) {
                    return None;
                }
                Some(Vec::new())
            }
            "LotteryRequest" => {
                let event = self.d["hitac"]["event"].as_str().unwrap_or("hitac");
                if cal.is_active(event, now) {
                    return None;
                }
                let have = p.resource("resource_lottery-capsule") as i64;
                let want = f.get("quantity").and_then(Value::as_i64).unwrap_or(0);
                if want > 0 {
                    // the fork also logs 'no event (capsules N)' and shows the "no capsules" screen
                    return None;
                }
                let history: Vec<Value> =
                    p.d.get("hitac_lottery")
                        .and_then(|s| s.get("history"))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                let logs: Vec<Value> = history
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        json!({
                            "_": "LotteryLogCommand",
                            "lcId": i + 1,
                            "date": e["date"],
                            "amountCapsules": e["count"],
                            "converter": "payment_lottery_text_hitacconverter",
                            "lotteryLogRewardCommandList": e["rewards"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .map(|r| json!({
                                    "_": "LotteryLogRewardCommand",
                                    "lootId": r[0], "amount": r[1],
                                }))
                                .collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                Some(vec![(
                    "LotteryRequestCommand".to_string(),
                    json!({
                        "lotteryLogCommandList": logs,
                        "change": 0,
                        "lotteryItems": have,
                        "quantity": have,
                    }),
                )])
            }
            "RzoneSignUpRequest" => Some(vec![(
                "RzoneStatusCommand".to_string(),
                json!({"statusType": {"_": "RzoneQueueingStatusModule"}}),
            )]),
            // cancel, confirmation (never arrives), withdrawal and leaving: back to the registration state
            "RzoneCancelSignUpRequest"
            | "RzoneConfirmRequest"
            | "RzoneCancelRequest"
            | "RzoneLeaveMapRequest" => Some(vec![(
                "RzoneStatusCommand".to_string(),
                json!({"statusType": {"_": "RzoneRegistrationStatusModule"}}),
            )]),
            _ => None,
        }
    }
}
