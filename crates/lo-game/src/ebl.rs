//! Eternal Black Light (`ebl.py`), the booster choice without a run: the info command with three empty options and no
//! skill point.

use crate::bundles::Msg;
use lo_save::Profile;
use serde_json::json;

#[derive(Default)]
pub struct Ebl;

impl Ebl {
    pub fn new() -> Ebl {
        Ebl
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
        let booster = |t: i64, v: i64| json!({"_": "EternalBlacklightBoosterCommand", "value": v, "boosterType": t});
        Some(vec![(
            "EternalBlacklightBoosterInfoCommand".to_string(),
            json!({
                "option1": booster(0, 0),
                "option2": booster(0, 0),
                "option3": booster(0, 0),
                "skillPointInfo": {"_": "EternalBlacklightSkillPointInfoCommand", "skillPoint": 0},
                "currentBooster": [],
            }),
        )])
    }
}
