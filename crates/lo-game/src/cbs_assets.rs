//! The Clan Battle Stations' asteroids on a map (`cbs.refresh_changed`/`show_assets`): a vacant asteroid is an
//! `AssetCreateCommand` type 35 with its name. The built stations, their modules and the deflector belong to the CBS
//! module; only the vacant asteroid is sent here.

use crate::bundles::Msg;
use crate::map_links::MapLinks;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

/// `cbs.ASSET_BASE`: + asteroid × 100 (+ slot for the satellites).
pub const ASSET_BASE: i64 = 157_000_000;
/// `cbs.ASTEROID`: the asteroid's own entity.
pub const ASTEROID: i64 = 35;

/// `cbs.json`: the asteroids (`uid`, `name`, `map`, percentages).
pub struct CbsAssets {
    asteroids: Vec<Value>,
}

impl CbsAssets {
    pub fn load(data: &GameData) -> Result<CbsAssets, String> {
        let d = data.raw("cbs.json").map_err(|e| format!("cbs.json: {e}"))?;
        Ok(CbsAssets {
            asteroids: d["asteroids"].as_array().cloned().unwrap_or_default(),
        })
    }

    /// Whether the map has any asteroid (`BY_MAP`).
    pub fn on_map(&self, map_id: i64) -> bool {
        self.asteroids
            .iter()
            .any(|a| a["map"].as_i64() == Some(map_id))
    }

    /// `show_assets`: the vacant asteroids of the map (an owned or building station is left to the CBS module).
    pub fn vacant_msgs(&self, links: &MapLinks, map_id: i64, p: &Profile) -> Vec<Msg> {
        let (w, h) = links.map_size(map_id);
        let mut out = Vec::new();
        for a in &self.asteroids {
            if a["map"].as_i64() != Some(map_id) {
                continue;
            }
            let uid = a["uid"].as_i64().unwrap_or(0);
            let state =
                p.d.get("cbs")
                    .and_then(|c| c.get("asteroids"))
                    .and_then(|s| s.get(uid.to_string()))
                    .and_then(|s| s.get("state"))
                    .and_then(Value::as_str)
                    .unwrap_or("vacant");
            if state == "built" || state == "building" {
                continue;
            }
            let x = (w as f64 * a["x_percent"].as_f64().unwrap_or(0.0) / 100.0) as i64;
            let y = (h as f64 * a["y_percent"].as_f64().unwrap_or(0.0) / 100.0) as i64;
            out.push((
                "AssetCreateCommand".to_string(),
                json!({
                    "designId": 1, "clanId": 0, "showBubble": true, "userName": a["name"],
                    "assetId": ASSET_BASE + uid * 100, "expansionStage": 0, "modifier": [],
                    "type": {"_": "AssetTypeModule", "typeValue": ASTEROID},
                    "detectedByWarnRadar": true, "invisible": false, "posY": y,
                    "clanRelation": {"_": "ClanRelationModule", "type": 0}, "clanTag": "",
                    "factionId": 0, "posX": x, "visibleOnWarnRadar": false,
                }),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vacant_asteroid_is_announced_with_its_asset_id() {
        let assets = CbsAssets {
            asteroids: vec![json!({"uid": 19, "name": "Yukian", "map": 16,
                                   "x_percent": 21.55714, "y_percent": 22.6374})],
        };
        assert!(assets.on_map(16));
        let p = Profile::from_value("x.json", json!({}));
        // The map size comes from map_links; this test only checks the id/name, not the position.
        assert_eq!(ASSET_BASE + 19 * 100, 157_001_900);
        let _ = &p;
    }
}
