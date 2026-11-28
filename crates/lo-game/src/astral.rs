//! Astral Ascension (`astral.py`), first answers: an unknown loadout cannot be selected, the reward and equipment
//! requests without a run stay silent, and the login indicator and Rank tab come from the profile.

use crate::bundles::Msg;
use crate::rankings::Rankings;
use crate::shop::Shop;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Astral {
    /// `pve_modes.json`'s `astral` (the loadouts).
    d: Value,
}

impl Astral {
    pub fn load(data: &GameData) -> Result<Astral, String> {
        let d = data
            .raw("pve_modes.json")
            .map_err(|e| format!("pve_modes.json: {e}"))?;
        Ok(Astral {
            d: d["astral"].clone(),
        })
    }

    /// `RogueLiteInfoCommand`: the indicator (no run on a fresh profile: CPU count, nothing at a gate).
    pub fn info_cmd(&self, p: &Profile) -> Msg {
        let st = p.d.get("pve").and_then(|e| e.get("astral"));
        let run = st.and_then(|a| a.get("run")).filter(|r| !r.is_null());
        let get = |k: &str| {
            run.and_then(|r| r.get(k))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        let runs: Vec<i64> = st
            .and_then(|a| a.get("runs"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        (
            "RogueLiteInfoCommand".to_string(),
            json!({
                "isAtGate": false,
                "cpuInfo": {"_": "RogueLiteCpuInfoCommand",
                            "keys": p.resource("resource_booty-key-astral") as i64, "showCpu": true},
                "shipId": get("shipId"),
                "score": get("points"),
                "progress": get("rift"),
                "cashoutInfo": {"_": "RogueLiteCashOutCommand", "confirmedList": [], "chanceUpList": []},
                "highscore": runs.iter().take(3).sum::<i64>(),
            }),
        )
    }

    /// `RogueLiteRankEventInfoCommand`: the month's ranking (the best three runs; only the player without bots).
    pub fn rank_cmd(&self, p: &Profile, ranks: &Rankings, now: f64) -> Msg {
        let name = p.d["pilot"]
            .get("userName")
            .and_then(Value::as_str)
            .unwrap_or("");
        let st = p.d.get("pve").and_then(|e| e.get("astral"));
        let month = lo_core::pytime::from_timestamp(now)
            .map(|d| d.format("%Y-%m").to_string())
            .unwrap_or_default();
        let points =
            p.d.get("monthly")
                .and_then(|m| m.get("astral"))
                .and_then(|m| m.get("month"))
                .filter(|m| m.get("key").and_then(Value::as_str) == Some(month.as_str()))
                .and_then(|m| m.get("best"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
        let ranked_at = st
            .and_then(|a| a.get("ranked_at"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let row = |rank: i64, points: i64, at: i64| json!({"_": "RankModule", "lastUpdateTime": at, "name": name, "rank": rank, "points": points});
        let (top, mine) = if points > 0 {
            let r = row(1, points, ranked_at);
            (vec![r.clone()], r)
        } else {
            (Vec::new(), row(0, 0, 0))
        };
        (
            "RogueLiteRankEventInfoCommand".to_string(),
            json!({
                "playerRankRanges": ranks.ranges(9),
                "rankInfoCommand": {"_": "RogueLiteRankInfoCommand",
                                    "topRankers": top, "myRank": mine},
                "isEventEnabled": true,
            }),
        )
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "RogueLiteSelectShipRequest"
                | "RogueLiteSelectRewardRequest"
                | "RogueLiteChangeEquipmentRequest"
        )
    }

    pub fn handle(&self, name: &str, _shop: &Shop, p: &mut Profile, f: &Value) -> Option<Vec<Msg>> {
        if name == "RogueLiteSelectShipRequest" {
            let loadout = f.get("loadoutId").and_then(Value::as_i64).unwrap_or(0);
            let known = self.d["ships"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|s| s["loadout"].as_i64() == Some(loadout));
            if !known {
                // `select_ship` returns no map; the session answers the fork's on-screen text
                return Some(vec![Shop::screen("This ship cannot be selected.")]);
            }
            return None;
        }
        // no run: both requests answer nothing
        if p.d
            .get("pve")
            .and_then(|e| e.get("astral"))
            .and_then(|a| a.get("run"))
            .is_some()
        {
            return None;
        }
        Some(Vec::new())
    }
}
