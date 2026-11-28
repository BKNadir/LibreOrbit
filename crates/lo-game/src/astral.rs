//! Astral Ascension (`astral.py`), first answers: an unknown loadout cannot be selected, and the reward and
//! equipment requests without a run stay silent.

use crate::bundles::Msg;
use crate::shop::Shop;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::Value;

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
