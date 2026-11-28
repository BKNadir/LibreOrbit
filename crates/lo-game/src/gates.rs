//! Galaxy Gates (OpenOrbit's `galaxy_gates.py`). Ported so far: the profile's gate records (`d`, `fresh`) and two
//! requests — the parts of a gate and the builder's saved spin amount. The builder window, spins, lives and the
//! gate maps come next.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

pub const ERR_NONE: i64 = 0;
pub const ERR_OTHER: i64 = 2;

pub struct Gates {
    /// `gates.json`: the gates and the builder's spin amounts.
    pub d: Value,
    /// gate uid -> gate key (`BY_ID`).
    pub by_id: Map<String, Value>,
}

impl Gates {
    pub fn load(data: &GameData) -> Result<Gates, String> {
        let d = data
            .raw("gates.json")
            .map_err(|e| format!("gates.json: {e}"))?;
        let by_id = d["gates"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((v["uid"].as_i64()?.to_string(), json!(k))))
            .collect();
        Ok(Gates { d, by_id })
    }

    /// `fresh`: a gate's record in the profile.
    fn fresh(&self, key: &str, old: Option<&Value>) -> Value {
        let g = &self.d["gates"][key];
        let next: Vec<Value> = old
            .and_then(|o| o.get("next"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out = json!({
            "parts": next, "ready": false, "wave": 0,
            "hp": g["hp"].as_i64().unwrap_or(0), "lives_bought": 0,
            "done": old.and_then(|o| o.get("done")).cloned().unwrap_or(json!(0)),
        });
        if g.get("sources").is_some() {
            out["source"] = json!({});
        }
        out
    }

    /// `Gates.d`: the profile's gate section with every gate's record.
    pub fn ensure(&self, p: &mut Profile) {
        if !p.d["gates"].is_object() {
            p.d["gates"] = json!({"energy": 0, "multiplier": 0, "spin": 1,
                                  "log_disk": 0, "voucher": 0, "gates": {}});
        }
        if !p.d["gates"]["gates"].is_object() {
            p.d["gates"]["gates"] = json!({});
        }
        let keys: Vec<String> = self.d["gates"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            let have = p.d["gates"]["gates"].get(&key).is_some();
            if !have {
                let rec = self.fresh(&key, None);
                p.d["gates"]["gates"][&key] = rec;
                p.mark_dirty();
            } else if self.d["gates"][&key].get("sources").is_some()
                && !p.d["gates"]["gates"][&key]["source"].is_object()
            {
                p.d["gates"]["gates"][&key]["source"] = json!({});
            }
        }
    }

    /// `part_ids`: the collected parts, sorted.
    fn part_ids(p: &Profile, key: Option<&str>) -> Vec<Value> {
        let Some(key) = key else {
            return Vec::new();
        };
        let mut parts: Vec<Value> = p.d["gates"]["gates"][key]["parts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        parts.sort_by(|a, b| match (a.as_i64(), b.as_i64()) {
            (Some(x), Some(y)) => x.cmp(&y),
            _ => a.to_string().cmp(&b.to_string()),
        });
        parts
    }

    /// `parts_cmd`: `GalaxyGateBuilderGetGatePartsRequest`.
    pub fn parts_cmd(&self, p: &Profile, f: &Value) -> Msg {
        let gid = f.get("gateId").and_then(Value::as_i64).unwrap_or(0);
        let key = self
            .by_id
            .get(&gid.to_string())
            .and_then(Value::as_str)
            .map(str::to_string);
        (
            "GalaxyGateBuilderGetGatePartsCommand".to_string(),
            json!({
                "gateId": gid,
                "gatePartIds": Self::part_ids(p, key.as_deref()),
                "errorCode": if key.is_some() { ERR_NONE } else { ERR_OTHER },
            }),
        )
    }

    /// `life_price`: the next life's price (-1 while the gate is not ready).
    fn life_price(&self, p: &Profile, key: &str) -> i64 {
        let g = &p.d["gates"]["gates"][key];
        if !g["ready"].as_bool().unwrap_or(false) {
            return -1;
        }
        let pr = self.d["life_prices"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let n = g["lives_bought"].as_i64().unwrap_or(0) as usize;
        pr.get(n.min(pr.len().saturating_sub(1)))
            .and_then(Value::as_i64)
            .unwrap_or(-1)
    }

    /// `buy_life`: `GalaxyGateBuilderBuyLifeRequest`.
    pub fn buy_life(&self, p: &Profile, f: &Value) -> Msg {
        let gid = f.get("gateId").and_then(Value::as_i64).unwrap_or(0);
        let key = self
            .by_id
            .get(&gid.to_string())
            .and_then(Value::as_str)
            .map(str::to_string);
        let price = key.as_deref().map_or(-1, |k| self.life_price(p, k));
        let err = if price < 0 {
            ERR_OTHER
        } else {
            let money = p.d["pilot"]
                .get("uridium")
                .and_then(lo_save::hangar::num)
                .unwrap_or(0.0) as i64;
            if money < price { 1 } else { ERR_NONE }
        };
        let g = key
            .as_deref()
            .map_or(json!(-1), |k| p.d["gates"]["gates"][k]["hp"].clone());
        let mult = key.as_deref().map_or(0, |k| {
            if ["alpha", "beta", "gamma"].contains(&k) {
                p.d["gates"]["multiplier"].as_i64().unwrap_or(0)
            } else {
                p.d["gates"]["gates"][k]
                    .get("multiplier")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
            }
        });
        (
            "GalaxyGateBuilderBuyLifeCommand".to_string(),
            json!({
                "samples": p.d["gates"]["energy"].as_i64().unwrap_or(0),
                "multiplier": mult, "gateId": gid, "errorCode": err,
                "lifePrice": price,
                "money": p.d["pilot"].get("uridium").cloned().unwrap_or(json!(0)),
                "gateMode": key.unwrap_or_default(), "livesLeft": g,
            }),
        )
    }

    /// `save_spin`: the spin amount chosen in the builder (no reply).
    pub fn save_spin(&self, p: &mut Profile, f: &Value) {
        let n = f.get("spinAmount").cloned().unwrap_or(Value::Null);
        let allowed = self.d["spin_amounts"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| *v == n);
        if allowed {
            p.d["gates"]["spin"] = n;
            p.mark_dirty();
        }
    }
}
