//! Mode passes (`mode_passes.py`, `VoyagersPassCommand`/`TrinityTrialsPassCommand`): the scored monthly tracks and
//! their windows. Ported so far: the list commands (the claimed rewards come next).

use crate::bundles::Msg;
use chrono::Datelike;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

const CLAIMED: i64 = 1;
const CLAIMABLE: i64 = 2;
const BELOW_LEVEL: i64 = 3;

pub struct ModePasses {
    /// `pve_modes.json`.
    d: Value,
}

impl ModePasses {
    pub fn load(data: &GameData) -> Result<ModePasses, String> {
        let d = data
            .raw("pve_modes.json")
            .map_err(|e| format!("pve_modes.json: {e}"))?;
        Ok(ModePasses { d })
    }

    fn period(now: f64) -> String {
        lo_core::pytime::localtime(now as i64)
            .map(|t| t.at.format("%Y-%m").to_string())
            .unwrap_or_default()
    }

    fn seconds_left(now: f64) -> i64 {
        let Some(t) = lo_core::pytime::localtime(now as i64) else {
            return 0;
        };
        let date = t.at.date();
        let (y, m) = (
            date.year() + i32::from(date.month() == 12),
            date.month() % 12 + 1,
        );
        let Some(next) =
            chrono::NaiveDate::from_ymd_opt(y, m, 1).and_then(|d| d.and_hms_opt(0, 0, 0))
        else {
            return 0;
        };
        (lo_core::pytime::timestamp(next) - now).max(0.0) as i64
    }

    fn state<'a>(
        &self,
        p: &'a mut Profile,
        name: &str,
        now: f64,
    ) -> &'a mut serde_json::Map<String, Value> {
        let period = Self::period(now);
        let d = p.d.as_object_mut().expect("profile");
        let passes = d
            .entry("passes")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("passes");
        let s = passes
            .entry(name.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("pass");
        if s.get("period").and_then(Value::as_str) != Some(period.as_str()) {
            s.clear();
            s.insert("period".into(), json!(period));
            s.insert("points".into(), json!(0));
            s.insert("vip".into(), json!(false));
            s.insert("claimed".into(), json!({"n": [], "v": []}));
            s.insert("carry".into(), json!([]));
        }
        s
    }

    fn vip(&self, p: &Profile, name: &str) -> bool {
        let Some(s) = p.d.get("passes").and_then(|g| g.get(name)) else {
            return false;
        };
        if s.get("vip").and_then(Value::as_bool).unwrap_or(false) {
            return true;
        }
        let badge = self.d[name]["vip"].as_str().unwrap_or("");
        p.resource(badge) > 0.0
    }

    fn level(&self, p: &Profile, name: &str) -> i64 {
        let points = p.d["passes"][name]["points"].as_i64().unwrap_or(0);
        self.d[name]["reward_pass"]["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t.as_i64().is_some_and(|t| points >= t))
            .count() as i64
    }

    fn status(&self, p: &Profile, name: &str, lvl: i64, vip: bool) -> i64 {
        let claimed = if vip { "v" } else { "n" };
        let list = p.d["passes"][name]["claimed"][claimed]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if list.iter().any(|x| x.as_i64() == Some(lvl)) {
            return CLAIMED;
        }
        if lvl > self.level(p, name) {
            return BELOW_LEVEL;
        }
        if vip && !self.vip(p, name) {
            return 0;
        }
        CLAIMABLE
    }

    /// `cmd`: the pass window (`VoyagersPassCommand`/`TrinityTrialsPassCommand`).
    fn cmd(&self, p: &mut Profile, name: &str, cmd: &str, now: f64) -> Msg {
        self.state(p, name, now);
        let rp = &self.d[name]["reward_pass"];
        let levels = rp["levels"].as_array().cloned().unwrap_or_default();
        let cur = self.level(p, name);
        let prev = if cur > 0 {
            levels
                .get((cur - 1) as usize)
                .and_then(Value::as_i64)
                .unwrap_or(0)
        } else {
            0
        };
        let nxt = if (cur as usize) < levels.len() {
            levels[cur as usize].as_i64().unwrap_or(0) - prev
        } else {
            0
        };
        let points = p.d["passes"][name]["points"].as_i64().unwrap_or(0);
        let items = |rows: &Value, vip: bool| -> Vec<Value> {
            rows.as_array()
                .into_iter()
                .flatten()
                .map(|r| {
                    let lvl = r[0].as_i64().unwrap_or(0);
                    json!({
                        "_": "PassItemModule", "level": lvl, "lootId": r[1], "amount": r[2],
                        "statusType": self.status(p, name, lvl, vip),
                    })
                })
                .collect()
        };
        (
            cmd.to_string(),
            json!({
                "isVip": self.vip(p, name),
                "normalItemList": items(&rp["free"], false),
                "vipItemList": items(&rp["vip"], true),
                "currentLevel": cur,
                "vipParams": rp["vip_params"],
                "remainSeconds": Self::seconds_left(now),
                "nextLevelExp": nxt,
                "currentExp": points - prev,
            }),
        )
    }

    fn claim_inner(
        &self,
        p: &mut Profile,
        name: &str,
        lvl: i64,
        vip: bool,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        now: f64,
    ) -> Option<Vec<Msg>> {
        self.state(p, name, now);
        if lvl == 0 {
            let rp = &self.d[name]["reward_pass"];
            let rows: Vec<(i64, String, i64, bool)> = {
                let mut out = Vec::new();
                for (v, list) in [(false, &rp["free"]), (true, &rp["vip"])] {
                    for r in list.as_array().into_iter().flatten() {
                        let l = r[0].as_i64().unwrap_or(0);
                        if self.status(p, name, l, v) == CLAIMABLE {
                            out.push((
                                l,
                                r[1].as_str().unwrap_or("").to_string(),
                                r[2].as_i64().unwrap_or(0),
                                v,
                            ));
                        }
                    }
                }
                out
            };
            if rows.is_empty() {
                return None;
            }
            let mut msgs = Vec::new();
            for (l, loot, n, v) in rows {
                if let Some(a) =
                    p.d["passes"][name]["claimed"][if v { "v" } else { "n" }].as_array_mut()
                {
                    a.push(json!(l));
                }
                p.mark_dirty();
                msgs.extend(grant(p, &loot, n));
            }
            return Some(msgs);
        }
        if self.status(p, name, lvl, vip) != CLAIMABLE {
            return None;
        }
        let key = if vip { "vip" } else { "free" };
        let loot = self.d[name]["reward_pass"][key]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r[0].as_i64() == Some(lvl))
            .map(|r| {
                (
                    r[1].as_str().unwrap_or("").to_string(),
                    r[2].as_i64().unwrap_or(0),
                )
            })?;
        if let Some(a) = p.d["passes"][name]["claimed"][if vip { "v" } else { "n" }].as_array_mut()
        {
            a.push(json!(lvl));
        }
        p.mark_dirty();
        Some(grant(p, &loot.0, loot.1))
    }

    /// `pass_claim`: the reward (or its refusal, logged) and the window.
    #[allow(clippy::too_many_arguments)]
    pub fn claim(
        &self,
        name: &str,
        f: &Value,
        p: &mut Profile,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let (mode, cmd, label) = if name == "VoyagersClaimPassRewardRequest" {
            ("voyagers", "VoyagersPassCommand", "Voyagers' Ascent")
        } else {
            ("trinity", "TrinityTrialsPassCommand", "Trinity Trials")
        };
        let lvl = f.get("rewardLevel").and_then(Value::as_i64).unwrap_or(0);
        let vip = f.get("isVip").is_some_and(lo_core::settings::truthy);
        let mut out = match self.claim_inner(p, mode, lvl, vip, grant, now) {
            Some(msgs) => msgs,
            None => {
                log(&format!("   {label} pass: cannot be taken (level {lvl})"));
                Vec::new()
            }
        };
        out.push(self.cmd(p, mode, cmd, now));
        out
    }

    pub fn handle(&self, name: &str, f: &Value, p: &mut Profile, now: f64) -> Option<Vec<Msg>> {
        match name {
            "VoyagersUIRequest" => Some(vec![self.cmd(p, "voyagers", "VoyagersPassCommand", now)]),
            "TrinityTrialsUIRequest" => {
                // optionalType 1 (PASS) is the pass list; INIT and DROP_LEVEL also carry the OS window, not ported
                if f.get("optionalType").and_then(Value::as_i64).unwrap_or(0) == 1 {
                    Some(vec![self.cmd(
                        p,
                        "trinity",
                        "TrinityTrialsPassCommand",
                        now,
                    )])
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
