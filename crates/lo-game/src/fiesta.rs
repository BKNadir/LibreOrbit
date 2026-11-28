//! Fiesta Gate (Birthday; `fiesta.py`), outside its event: the points window, a claim with no level reached and the
//! entry window's list. The gates themselves come with the event gate engine.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::items::ItemData;
use crate::shop::Shop;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Fiesta {
    /// `extra_events.json`'s `fiesta`.
    d: Value,
}

impl Fiesta {
    pub fn load(data: &GameData) -> Result<Fiesta, String> {
        let d = data
            .raw("extra_events.json")
            .map_err(|e| format!("extra_events.json: {e}"))?["fiesta"]
            .clone();
        Ok(Fiesta { d })
    }

    fn ensure<'a>(&self, p: &'a mut Profile) -> &'a mut serde_json::Map<String, Value> {
        let d = p.d.as_object_mut().expect("profile");
        let st = d
            .entry("fiesta")
            .or_insert_with(|| json!({"ap": 0, "claimed": [], "on": 1}))
            .as_object_mut()
            .expect("fiesta");
        st.entry("ap").or_insert(json!(0));
        st.entry("claimed").or_insert_with(|| json!([]));
        st.entry("on").or_insert(json!(1));
        st
    }

    /// `level`: (level reached, points in the next level, the next level's points).
    fn level(&self, ap: i64) -> (i64, i64, i64) {
        let mut ap = ap;
        let mut lv = 0;
        for row in self.d["track"].as_array().into_iter().flatten() {
            let need = row["ap"].as_i64().unwrap_or(0);
            if ap < need {
                return (lv, ap, need);
            }
            ap -= need;
            lv += 1;
        }
        let last = self.d["track"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|r| r["ap"].as_i64())
            .unwrap_or(1);
        (lv, last, last)
    }

    /// `point_cmd`: `Birthday2025PointRewardCommand`.
    fn point_cmd(&self, p: &mut Profile, open: bool) -> Msg {
        let ap = self
            .ensure(p)
            .get("ap")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let claimed: Vec<Value> = p.d["fiesta"]["claimed"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let (lv, cur, need) = self.level(ap);
        let shows: Vec<Value> = self.d["track"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let (loot, amount) = r["items"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(Value::as_array)
                    .map(|x| {
                        (
                            x.first().cloned().unwrap_or(json!("")),
                            x.get(1).cloned().unwrap_or(json!(0)),
                        )
                    })
                    .unwrap_or((json!(""), json!(0)));
                json!({"_": "EventLootShowCommand", "lootId": loot, "bg": "", "lootAmount": amount})
            })
            .collect();
        let mut claimed = claimed;
        claimed.sort_by_key(|v| v.as_i64().unwrap_or(0));
        (
            "Birthday2025PointRewardCommand".to_string(),
            json!({"openWindow": open, "curRewardLevel": lv, "curPoints": cur,
                   "curLevelPoints": need, "lootShowCommandList": shows,
                   "claimedIndexes": claimed}),
        )
    }

    /// `gate_cmd`: the entry window's list (`Birthday2025GateWindowCommand`).
    fn gate_cmd(&self, p: &mut Profile) -> Msg {
        let on = self
            .ensure(p)
            .get("on")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let coupon = self.d["voucher"].as_str().unwrap_or("");
        let cmds: Vec<Value> = self.d["difficulties"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|z| {
                let g = &self.d["gates"][z["gate"].as_str().unwrap_or("")];
                let o = &g["reward"];
                let probs: Vec<Value> = o["chance"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| {
                        json!({
                            "_": "LootProbabilityModule", "lootId": r[0],
                            "minLootAmount": r[1], "maxLootAmount": r[1],
                            "probabilityPercentage": (r[2].as_f64().unwrap_or(0.0) * 100000.0).round_ties_even() / 1000.0,
                        })
                    })
                    .collect();
                let mut shows: Vec<Value> = o["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| {
                        json!({"_": "EventLootShowCommand", "lootId": r[0], "lootAmount": r[1], "bg": ""})
                    })
                    .collect();
                if let Some(ep) = o.get("ep").and_then(Value::as_i64).filter(|e| *e > 0) {
                    shows.insert(0, json!({"_": "EventLootShowCommand", "lootId": "currency_experience",
                                           "lootAmount": ep, "bg": ""}));
                }
                json!({
                    "_": "Birthday2025GateRewardCommand", "level": z["level"],
                    "costAmount": z["voucher"], "costLootId": coupon,
                    "lootProbabilityModuleList": probs, "lootShowCommandList": shows,
                })
            })
            .collect();
        (
            "Birthday2025GateWindowCommand".to_string(),
            json!({"curLevel": on, "curLootAmount": p.resource(coupon) as i64, "commandList": cmds}),
        )
    }

    fn active(&self, cal: &EventCalendar, now: f64) -> bool {
        cal.is_active("fiesta", now)
    }

    /// `handle`: the points window, a claim and the entry window while the event is closed.
    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        shop: &Shop,
        items: &ItemData,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
    ) -> Option<Vec<Msg>> {
        let open = self.active(cal, now);
        match name {
            "Birthday2025PointRewardRequest" => {
                let window = f.get("openWindow").is_some_and(lo_core::settings::truthy);
                if open || !window {
                    return Some(Vec::new());
                }
                Some(vec![self.point_cmd(p, window)])
            }
            "Birthday2025ClaimRequest" => {
                if open {
                    return None;
                }
                // with no AP no level is reached, so nothing is claimed; the window and the money follow
                self.ensure(p);
                let mut out = vec![self.point_cmd(p, false)];
                out.extend(shop.money_msgs(items, p));
                Some(out)
            }
            "Birthday2025GateEnterRequest" => {
                if open {
                    return None;
                }
                self.ensure(p);
                Some(vec![self.gate_cmd(p)])
            }
            _ => None,
        }
    }
}
