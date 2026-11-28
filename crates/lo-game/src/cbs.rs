//! Clan Battle Station (`cbs.py`), without a station: the module requests for an unknown asteroid answer the
//! "unspecified" error, and repairing an unknown module answers nothing (the empty answer is still sent, as `game.py`
//! does).

use crate::bundles::Msg;
use lo_save::Profile;
use serde_json::json;

#[derive(Default)]
pub struct Cbs;

impl Cbs {
    pub fn new() -> Cbs {
        Cbs
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "EquipModuleRequest"
                | "UnequipModuleRequest"
                | "BuildStationRequest"
                | "DeflectorShieldStatusChangeRequest"
                | "EmergencyRepairRequest"
                | "HangarShipRepairModuleRequest"
        )
    }

    pub fn handle(&self, name: &str, p: &mut Profile) -> Vec<Msg> {
        let _ = p;
        if name == "HangarShipRepairModuleRequest" {
            // the module is not in the inventory: the fork answers nothing
            return Vec::new();
        }
        vec![(
            "BattleStationErrorCommand".to_string(),
            json!({"type": 0}), // UNSPECIFIED: no such asteroid
        )]
    }
}
