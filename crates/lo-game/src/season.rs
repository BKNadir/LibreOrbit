//! Season Pass (`season.py`), the level purchase refusal: buying no level or without enough uridium answers the failed
//! command and the fork's log line.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Season {
    /// `tickets.json`'s `season` (the uridium cost per level).
    d: Value,
}

impl Season {
    pub fn load(data: &GameData) -> Result<Season, String> {
        let d = data
            .raw("tickets.json")
            .map_err(|e| format!("tickets.json: {e}"))?;
        Ok(Season {
            d: d["season"].clone(),
        })
    }

    pub fn handles(name: &str) -> bool {
        name == "SeasonPassLevelPurchaseRequest"
    }

    pub fn handle(
        &self,
        name: &str,
        p: &mut Profile,
        f: &Value,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        let _ = name;
        let costs: Vec<i64> = self.d["uridium_cost"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        let max_level = costs.len().saturating_sub(1) as i64;
        let amount = f.get("amount").and_then(Value::as_i64).unwrap_or(0);
        let n = amount.max(0).min(max_level);
        let cost: i64 = costs.iter().skip(1).take(n as usize).copied().sum();
        let uridium = p.d["pilot"]
            .get("uridium")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if n == 0 || uridium < cost as f64 {
            log(&format!(
                "   Season Pass level could not be bought: {n} levels, {cost} U"
            ));
            return Some(vec![(
                "SeasonPassLevelPurchaseCommand".to_string(),
                json!({"success": false}),
            )]);
        }
        // a real purchase also sets the points and sends the grid; not ported yet
        None
    }
}
