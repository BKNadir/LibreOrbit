//! Eternal Black Light (`ebl.py`), the booster choice without a run, the indicator and the Rank tab from the profile.

use crate::bundles::Msg;
use crate::rankings::Rankings;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Ebl {
    /// `pve_modes.json`'s `ebl` (the CPU's ammo id, the maps).
    d: Value,
}

impl Ebl {
    pub fn load(data: &GameData) -> Result<Ebl, String> {
        let d = data
            .raw("pve_modes.json")
            .map_err(|e| format!("pve_modes.json: {e}"))?;
        Ok(Ebl {
            d: d["ebl"].clone(),
        })
    }

    fn state(p: &Profile) -> Option<&Value> {
        p.d.get("pve")
            .and_then(|e| e.get("ebl"))
            .filter(|b| b.is_object())
    }

    fn booster(t: i64, v: i64) -> Value {
        json!({"_": "EternalBlacklightBoosterCommand", "value": v, "boosterType": t})
    }

    /// `booster_cmd`: the three options, the skill point and the active boosters (none without a run).
    fn booster_cmd(&self, p: &Profile) -> Value {
        let run = Self::state(p)
            .and_then(|b| b.get("run"))
            .filter(|r| !r.is_null());
        let options = |i: usize| {
            run.and_then(|r| r.get("option"))
                .and_then(Value::as_array)
                .and_then(|a| a.get(i))
                .and_then(Value::as_array)
                .map(|o| {
                    (
                        o.first().and_then(Value::as_i64).unwrap_or(0),
                        o.get(1).and_then(Value::as_i64).unwrap_or(0),
                    )
                })
                .unwrap_or((0, 0))
        };
        let mut active: Vec<(String, i64)> = run
            .and_then(|r| r.get("active"))
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(t, v)| Some((t.clone(), v.as_i64()?)))
            .collect();
        active.sort_by(|a, b| a.0.cmp(&b.0));
        let points = run
            .and_then(|r| r.get("points"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        json!({
            "_": "EternalBlacklightBoosterInfoCommand",
            "option1": Self::booster(options(0).0, options(0).1),
            "option2": Self::booster(options(1).0, options(1).1),
            "option3": Self::booster(options(2).0, options(2).1),
            "skillPointInfo": {"_": "EternalBlacklightSkillPointInfoCommand", "skillPoint": points},
            "currentBooster": active
                .iter()
                .map(|(t, v)| Self::booster(t.parse::<i64>().unwrap_or(0), *v))
                .collect::<Vec<_>>(),
        })
    }

    /// `EternalBlacklightInfoCommand`: the waves, the CPU count and the boosters.
    pub fn info_cmd(&self, p: &Profile) -> Msg {
        let run = Self::state(p).and_then(|b| b.get("run"));
        let best = Self::state(p)
            .and_then(|b| b.get("best"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let wave = run
            .and_then(|r| r.get("wave"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let cpu = self.d["cpu"].as_str().unwrap_or("");
        (
            "EternalBlacklightInfoCommand".to_string(),
            json!({
                "waveInfo": {"_": "EternalBlacklightWaveInfoCommand", "furthestWave": best,
                             "currentWave": wave},
                "cpuInfoCommand": {"_": "EternalBlacklightCpuInfoCommand",
                                   "cpuCount": p.ammo(cpu) as i64},
                "boosterInfoCommand": self.booster_cmd(p),
            }),
        )
    }

    /// `when`: the Rank tab's last update (`best_at`, ms or seconds).
    fn when(&self, p: &Profile) -> String {
        let t = Self::state(p)
            .and_then(|b| b.get("best_at"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if t == 0.0 {
            return String::new();
        }
        let secs = if t > 1e11 { t / 1000.0 } else { t };
        lo_core::pytime::from_timestamp(secs)
            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    }

    /// `EternalBlacklightRankingEventInfoCommand`: the month's ranking (furthest wave; only the player without bots).
    pub fn rank_cmd(&self, p: &Profile, ranks: &Rankings, now: f64) -> Msg {
        let name = p.d["pilot"]
            .get("userName")
            .and_then(Value::as_str)
            .unwrap_or("");
        let best = Self::state(p)
            .and_then(|b| b.get("best"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let when = self.when(p);
        let row = |rank: i64, waves: i64, at: &str| {
            json!({"_": "EternalBlacklightRankModule", "waves": waves, "name": name,
                   "rank": rank, "lastUpdateTime": at})
        };
        let (top, mine) = if best > 0 {
            let r = row(1, best, &when);
            (vec![r.clone()], r)
        } else {
            (Vec::new(), row(0, 0, ""))
        };
        let _ = now;
        (
            "EternalBlacklightRankingEventInfoCommand".to_string(),
            json!({
                "playerRankRanges": ranks.ranges(7),
                "rankInfoCommand": {"_": "EternalBlacklightRankInfoCommand",
                                    "topRankers": top, "myRank": mine},
                "isEventEnabled": true,
            }),
        )
    }

    pub fn handle(&self, name: &str, p: &mut Profile) -> Option<Vec<Msg>> {
        if name != "EternalBlacklightChooseOptionRequest" {
            return None;
        }
        if p.d
            .get("pve")
            .and_then(|e| e.get("ebl"))
            .and_then(|b| b.get("run"))
            .is_some()
        {
            return None;
        }
        Some(vec![(
            "EternalBlacklightBoosterInfoCommand".to_string(),
            self.booster_cmd(p),
        )])
    }
}
