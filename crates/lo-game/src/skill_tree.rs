//! Pilot skill tree (OpenOrbit's `skill_tree.py`, data `skills.json`). Ported so far: the shield look sent at login
//! (`shield_cmd`) and the profile state it reads. Converting log disks, levelling and resetting come with the shop/panel.

use lo_core::GameData;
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
