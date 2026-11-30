//! Pilot skill tree (OpenOrbit's `skill_tree.py`, data `skills.json`). Ported so far: the shield look sent at login
//! (`shield_cmd`) and the profile state it reads. Converting log disks, levelling and resetting come with the shop/panel.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::ship_module::ShipModules;
use lo_core::pyrandom::Random;
use lo_data::GameData;
use lo_save::Profile;
use lo_save::hangar::num;
use serde_json::{Map, Value, json};

/// The final level of Shield Engineering gives the bubble.
pub const SHIELD_ENGINEERING: &str = "17";
/// The final level of Shield Mechanics gives the white shield.
pub const SHIELD_MECHANICS: &str = "8";

pub struct SkillTree {
    /// `skills.json`.
    pub y: Value,
}

impl SkillTree {
    pub fn load(data: &GameData) -> Result<SkillTree, String> {
        let y = data
            .raw("skills.json")
            .map_err(|e| format!("skills.json: {e}"))?;
        Ok(SkillTree { y })
    }

    fn skills(&self) -> &Value {
        &self.y["skills"]
    }

    /// `level(p, sid)`.
    pub fn level(&self, p: &mut Profile, sid: &str) -> i64 {
        state(p)
            .get("level")
            .and_then(|l| l.get(sid))
            .and_then(num)
            .unwrap_or(0.0) as i64
    }

    /// `maxed(p, sid)`: the skill is at its final level.
    pub fn maxed(&self, p: &mut Profile, sid: &str) -> bool {
        let values = self.skills()[sid]["values"].as_array().map_or(0, Vec::len);
        self.level(p, sid) >= values as i64
    }

    /// `mods`: the skills' bonuses (percentages as ratios, Ship Hull absolute). Tier II continues tier I: if II is open,
    /// I does not count.
    pub fn mods(&self, p: &mut Profile) -> Vec<(String, f64)> {
        let levels = state(p)
            .get("level")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut out: Vec<(String, f64)> = Vec::new();
        for (sid, lv) in levels {
            let Some(s) = self.skills().get(&sid) else {
                continue;
            };
            let lv = num(&lv).unwrap_or(0.0) as i64;
            let effect = s.get("effect").and_then(Value::as_str).unwrap_or("");
            if lv == 0 || effect.is_empty() {
                continue;
            }
            if sid.ends_with('a') && self.level(p, &format!("{}b", &sid[..sid.len() - 1])) > 0 {
                continue;
            }
            let v = s["values"]
                .get((lv - 1).max(0) as usize)
                .and_then(num)
                .unwrap_or(0.0);
            let v = if s.get("unit").and_then(Value::as_str) == Some("absolute") {
                v
            } else {
                v / 100.0
            };
            match out.iter_mut().find(|(k, _)| k == effect) {
                Some(slot) => slot.1 += v,
                None => out.push((effect.to_string(), v)),
            }
        }
        out
    }

    /// The pilot points a log disk conversion caps at (the panel's `skill_points_max` default).
    const CAP: i64 = 50;

    /// `logs`: the Galaxy Gate generator's log disks (0 while `galaxy_gates.py` is not ported).
    fn logs(p: &Profile) -> i64 {
        p.d.get("gates")
            .and_then(|g| g.get("log_disk"))
            .and_then(num)
            .unwrap_or(0.0) as i64
    }

    /// `required`: log disks for the next pilot point (-1 at the cap).
    fn required(&self, p: &mut Profile) -> i64 {
        let tbl = self.y["log_disk"].as_array().cloned().unwrap_or_default();
        let n = state(p)["converted"].as_i64().unwrap_or(0);
        let cap = Self::CAP.max(tbl.len() as i64);
        if n >= cap {
            return -1;
        }
        tbl.get(n as usize)
            .or_else(|| tbl.last())
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }

    /// `reset_price`: uridium, doubling each reset after the table.
    fn reset_price(&self, p: &mut Profile) -> i64 {
        let tbl = self.y["resets"].as_array().cloned().unwrap_or_default();
        let n = state(p)["resets"].as_i64().unwrap_or(0) as usize;
        match tbl.get(n) {
            Some(v) => v.as_i64().unwrap_or(0),
            None => {
                let last = tbl.last().and_then(Value::as_i64).unwrap_or(0);
                last * 2i64.pow((n - tbl.len() + 1) as u32)
            }
        }
    }

    /// `info_list`: each skill's level.
    fn info_list(&self, p: &mut Profile) -> Vec<Value> {
        self.skills()
            .as_object()
            .into_iter()
            .flatten()
            .map(|(sid, _)| {
                json!({"_": "SkillTreeInfoCommand", "id": sid, "curLevel": self.level(p, sid)})
            })
            .collect()
    }

    /// `requirements_met`: the prerequisites' points.
    fn requirements_met(&self, p: &mut Profile, sid: &str) -> bool {
        self.skills()[sid]["prerequisite"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|r| {
                let mut pts: Vec<i64> = Vec::new();
                if let Some(list) = r["skills"].as_array() {
                    for x in list {
                        let s = x.as_str().unwrap_or("");
                        pts.push(self.level(p, s));
                    }
                }
                let need = r["points"].as_i64().unwrap_or(0);
                let ok = if r["type"].as_str() == Some("total") {
                    pts.iter().sum::<i64>()
                } else {
                    pts.iter().copied().min().unwrap_or(0)
                };
                ok >= need
            })
    }

    /// `list_cmd`: `SkillTreeListCommand`.
    pub fn list_cmd(&self, p: &mut Profile) -> Msg {
        let price = self.reset_price(p);
        let required = self.required(p);
        let list = self.info_list(p);
        let st = state(p).clone();
        (
            "SkillTreeListCommand".to_string(),
            json!({
                "resetPrice": price, "list": list,
                "researchPoints": st["points"].as_i64().unwrap_or(0),
                "resetCount": st["resets"].as_i64().unwrap_or(0),
                "logFiles": Self::logs(p), "required": required,
            }),
        )
    }

    /// `pilot_points`: the Pilot tab of the character editor — the points, the log disks, the price of the next point
    /// (-1 at the cap) and the cap.
    pub fn pilot_points(&self, p: &mut Profile, cap: Option<i64>) -> Value {
        let cap = cap.unwrap_or(Self::CAP);
        let tbl = self.y["log_disk"].as_array().cloned().unwrap_or_default();
        let st = state(p).clone();
        let n = st["converted"].as_i64().unwrap_or(0);
        let total = (tbl.len() as i64).max(cap);
        let required = if n >= total {
            -1
        } else {
            tbl.get(n as usize)
                .or_else(|| tbl.last())
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        json!({
            "points": st["points"].as_i64().unwrap_or(0),
            "converted": n,
            "log_disks": Self::logs(p),
            "required": required,
            "cap": total,
        })
    }

    /// `convert`: one pilot point for the log disks (`ConvertResearchPointsRequest`).
    pub fn convert(&self, p: &mut Profile, log: &dyn Fn(&str)) -> Msg {
        let need = self.required(p);
        let ok = need > 0 && need <= Self::logs(p);
        if ok {
            if let Some(g) = p.d.get_mut("gates").and_then(Value::as_object_mut) {
                let n = g.get("log_disk").and_then(num).unwrap_or(0.0) as i64;
                g.insert("log_disk".into(), json!((n - need).max(0)));
            }
            let st = state(p);
            let points = st["points"].as_i64().unwrap_or(0) + 1;
            st.insert("points".into(), json!(points));
            let converted = st["converted"].as_i64().unwrap_or(0) + 1;
            st.insert("converted".into(), json!(converted));
            p.mark_dirty();
        }
        let points = state(p)["points"].as_i64().unwrap_or(0);
        let required = self.required(p);
        if ok {
            log(&format!(
                "   pilot point: {need} log disks -> 1 point (points left {points})"
            ));
        }
        (
            "ConvertResearchPointsCommand".to_string(),
            json!({"required": required, "success": ok, "researchPoints": points,
                   "logfiles": Self::logs(p)}),
        )
    }

    /// `up_level`: a skill's next level (`UpLevelSkillTreeRequest`). The success path needs the
    /// Skylab storage (Seprom) and is left unanswered for now.
    pub fn up_level(
        &self,
        shop: &crate::shop::Shop,
        p: &mut Profile,
        f: &Value,
        log: &dyn Fn(&str),
    ) -> Option<Msg> {
        let sid = f
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let cur = self.level(p, &sid);
        let Some(s) = self.skills().get(&sid) else {
            log(&format!("   skill {sid} did not level up: no skill"));
            return Some((
                "UpLevelSkillTreeCommand".to_string(),
                json!({"id": sid, "researchPoints": state(p)["points"].as_i64().unwrap_or(0),
                       "stack": shop.stack_msg("eqt_error_generic"), "success": false,
                       "curLevel": cur}),
            ));
        };
        let cost = s["cost"]
            .as_array()
            .and_then(|a| a.get(cur as usize))
            .cloned();
        let Some(cost) =
            cost.filter(|_| (cur as usize) < s["values"].as_array().map_or(0, Vec::len))
        else {
            log(&format!("   skill {sid} did not level up: top level"));
            return Some((
                "UpLevelSkillTreeCommand".to_string(),
                json!({"id": sid, "researchPoints": state(p)["points"].as_i64().unwrap_or(0),
                       "stack": shop.stack_msg("eqt_error_generic"), "success": false,
                       "curLevel": cur}),
            ));
        };
        let points = state(p)["points"].as_i64().unwrap_or(0);
        let credits = p.d["pilot"].get("credits").and_then(num).unwrap_or(0.0) as i64;
        let cpoints = cost["points"].as_i64().unwrap_or(0);
        let ccredits = cost["credits"].as_i64().unwrap_or(0);
        let cseprom = cost["seprom"].as_i64().unwrap_or(0);
        let why = if !self.requirements_met(p, &sid) {
            Some("prerequisite")
        } else if points < cpoints {
            Some("not enough points")
        } else if credits < ccredits {
            Some("not enough credits")
        } else if cseprom > 0 {
            Some("not enough Seprom")
        } else {
            None
        };
        if let Some(w) = why {
            log(&format!("   skill {sid} did not level up: {w}"));
            let stack = match w {
                "prerequisite" => shop.reason("prerequisite"),
                "not enough points" => shop.reason("research_points"),
                "not enough credits" => shop.stack_msg("not_enough_credits"),
                _ => shop.stack_msg("tf_message_not_enough_seprom"),
            };
            return Some((
                "UpLevelSkillTreeCommand".to_string(),
                json!({"id": sid, "researchPoints": points, "stack": stack,
                       "success": false, "curLevel": cur}),
            ));
        }
        None
    }

    /// `reset`: the levels go back to their points (`ResetSkillTreeRequest`).
    #[allow(clippy::too_many_arguments)]
    pub fn reset(
        &self,
        shop: &crate::shop::Shop,
        items: &crate::items::ItemData,
        modules: &ShipModules,
        skills: &SkillTree,
        settings: &lo_core::settings::Settings,
        cal: Option<&EventCalendar>,
        p: &mut Profile,
        rng: &mut Random,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let price = self.reset_price(p);
        let spent: i64 = {
            let levels = state(p)["level"].as_object().cloned().unwrap_or_default();
            levels
                .iter()
                .filter(|(s, _)| self.skills().get(*s).is_some())
                .map(|(s, lv)| {
                    let lv = num(lv).unwrap_or(0.0) as usize;
                    self.skills()[s]["cost"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .take(lv)
                        .map(|c| c["points"].as_i64().unwrap_or(0))
                        .sum::<i64>()
                })
                .sum()
        };
        let uridium = p.d["pilot"].get("uridium").and_then(num).unwrap_or(0.0) as i64;
        let ok = spent > 0 && uridium >= price;
        if ok {
            {
                let st = state(p);
                st.insert("level".into(), json!({}));
                let points = st["points"].as_i64().unwrap_or(0) + spent;
                st.insert("points".into(), json!(points));
                let resets = st["resets"].as_i64().unwrap_or(0) + 1;
                st.insert("resets".into(), json!(resets));
            }
            if let Some(pl) = p.d["pilot"].as_object_mut() {
                pl.insert("uridium".into(), json!(uridium - price));
            }
            crate::ranks::money(p, "uridium", -price, "buy_SPECIAL", "", 0, Some(now));
            p.mark_dirty();
            log(&format!("   skills reset: {spent} points back, -{price} U"));
        }
        let st = state(p).clone();
        let reset_price = self.reset_price(p);
        let list = self.info_list(p);
        let logs = Self::logs(p);
        let mut out: Vec<Msg> = vec![(
            "ResetSkillTreeCommand".to_string(),
            json!({
                "resetPrice": reset_price,
                "stack": if ok { Value::Null } else { shop.stack_msg("eqt_error_generic") },
                "list": list, "logFiles": logs,
                "researchPoints": st["points"].as_i64().unwrap_or(0),
                "resetCount": st["resets"].as_i64().unwrap_or(0), "success": ok,
            }),
        )];
        if ok {
            out.extend(shop.money_msgs(items, p));
            out.extend(crate::stats::apply_stats(
                items, modules, skills, settings, p, rng, now, cal,
            ));
            out.push(self.shield_cmd(p));
        }
        out
    }

    /// `shield_cmd(p)`: `AttributeSkillShieldUpdateCommand` (0 none, 1 white shield, 2 bubble).
    pub fn shield_cmd(&self, p: &mut Profile) -> (String, Value) {
        let sid = if self.maxed(p, SHIELD_MECHANICS) {
            2
        } else if self.maxed(p, SHIELD_ENGINEERING) {
            1
        } else {
            0
        };
        (
            "AttributeSkillShieldUpdateCommand".to_string(),
            json!({
                "shieldSkillId": sid,
                "minSkinShieldTwinkle": 10,
                "maxSkinShieldTwinkle": 100,
            }),
        )
    }
}

/// `state(p)`: the profile's skill record, created with OpenOrbit's defaults.
fn state(p: &mut Profile) -> &mut Map<String, Value> {
    let d = p.d.as_object_mut().expect("profile");
    d.entry("skills")
        .or_insert_with(|| json!({"level": {}, "points": 0, "converted": 0, "resets": 0}))
        .as_object_mut()
        .expect("skills")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn tree() -> SkillTree {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        SkillTree::load(&GameData::new(dir.canonicalize().expect("data"), None)).expect("skills")
    }

    fn profile(level: Value) -> Profile {
        Profile::from_value("x.json", json!({"skills": {"level": level}}))
    }

    #[test]
    fn no_skill_no_shield() {
        let t = tree();
        let mut p = Profile::from_value("x.json", json!({}));
        let (name, f) = t.shield_cmd(&mut p);
        assert_eq!(name, "AttributeSkillShieldUpdateCommand");
        assert_eq!(f["shieldSkillId"], 0);
        assert_eq!(p.d["skills"]["points"], 0);
    }

    #[test]
    fn final_levels_choose_the_shield() {
        let t = tree();
        assert_eq!(
            t.shield_cmd(&mut profile(json!({"17": 999}))).1["shieldSkillId"],
            1
        );
        assert_eq!(
            t.shield_cmd(&mut profile(json!({"8": 999}))).1["shieldSkillId"],
            2
        );
        // Shield Mechanics wins when both are maxed
        assert_eq!(
            t.shield_cmd(&mut profile(json!({"8": 999, "17": 999}))).1["shieldSkillId"],
            2
        );
    }
}
