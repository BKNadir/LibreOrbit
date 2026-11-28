//! Item upgrades (OpenOrbit's `upgrades.py`). Ported so far: the data helpers the shop's login counters and the hangar
//! rows read (`INGREDIENTS`, `max_level`, `item_level`, `factor`, `badge`, `drone_level`, `busy`, `bonus_hour`,
//! `NO_TRAITS`). The Assembly window's build/collect/skip and Disassembly come with the shop.

use crate::event_calendar::EventCalendar;
use crate::items::ItemData;
use lo_save::Profile;
use lo_save::hangar::num;
use serde_json::Value;
use std::collections::HashSet;

pub const LASER: &str = "LASER_DAMAGE_UPGRADE";
pub const SHIELD: &str = "GENERATOR_SHIELD_UPGRADE";
pub const ROCKET: &str = "ROCKETLAUNCHER_DAMAGE_UPGRADE";
pub const DRONE_DAMAGE: &str = "DRONE_DAMAGE_UPGRADE";
pub const DRONE_SHIELD: &str = "DRONE_SHIELD_UPGRADE";

/// The hangar badge field per upgrade type (`BADGE`).
fn badge_field(kind: &str) -> Option<&'static str> {
    match kind {
        LASER | ROCKET => Some("damageUpgradeLevel"),
        SHIELD => Some("shieldUpgradeLevel"),
        "CANNON_DAMAGE_UPGRADE" => Some("cannonDamageUpgradeLevel"),
        "CANNON_DEF_UPGRADE" => Some("cannonDefUpgradeLevel"),
        "DRIVE_DAMAGE_UPGRADE" => Some("driveDamageUpgradeLevel"),
        "DRIVE_DEF_UPGRADE" => Some("driveDefUpgradeLevel"),
        _ => None,
    }
}

/// The items' upgrade classes (`UP` and `DIS` of `client_items.json`).
fn classes(items: &ItemData) -> impl Iterator<Item = &Value> + '_ {
    ["upgrades", "disassembly"]
        .into_iter()
        .flat_map(|group| items.client_items[group].as_object().into_iter().flatten())
        .map(|(_, recipe)| recipe)
}

/// The class an item upgrades under (`UP_OF`).
fn class_of<'a>(items: &'a ItemData, loot: &str) -> Option<&'a Value> {
    classes(items).find(|c| {
        c["items"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|i| i.as_str() == Some(loot))
    })
}

/// Every material the upgrade and Disassembly recipes cost (`INGREDIENTS`).
pub fn ingredients(items: &ItemData) -> HashSet<String> {
    let mut out = HashSet::new();
    for recipe in classes(items) {
        for level in recipe["levels"].as_array().into_iter().flatten() {
            for key in ["cost", "jump_to"] {
                for (loot, _) in level
                    .get(key)
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                {
                    out.insert(loot.clone());
                }
            }
        }
    }
    out
}

/// Items that only have `type` and `class_name` in the client's data (`NO_TRAITS`).
pub fn no_traits(items: &ItemData) -> HashSet<String> {
    items.client_items["items"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| {
            v.as_object()
                .is_some_and(|m| m.keys().all(|k| k == "type" || k == "class_name"))
        })
        .map(|(loot, _)| loot.clone())
        .collect()
}

/// `max_level(loot)`: the class's number of levels (0 when the item does not upgrade).
pub fn max_level(items: &ItemData, loot: &str) -> usize {
    class_of(items, loot)
        .and_then(|c| c["levels"].as_array().map(Vec::len))
        .unwrap_or(0)
}

/// `item_level(p, iid)`.
pub fn item_level(p: &Profile, iid: i64) -> i64 {
    p.d.get("upgrade_level")
        .and_then(|m| m.get(iid.to_string()))
        .and_then(num)
        .unwrap_or(0.0) as i64
}

/// `drone_level(x)`.
pub fn drone_level(x: &Value) -> i64 {
    x.get("upgrade").and_then(num).unwrap_or(0.0) as i64
}

/// `badge(loot, level)`: the hangar rows that show the level ("key,displayed level"), empty at level 0.
pub fn badge(items: &ItemData, loot: &str, level: i64) -> Vec<String> {
    if level == 0 {
        return Vec::new();
    }
    items.client_items["items"][loot]["upgrade"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|u| u["type"].as_str().and_then(badge_field))
        .map(|field| format!("{field},{}", level + 1))
        .collect()
}

/// `factor(loot, level, kind)`: 1 + level x percent (1 when the item has no bonus of that type).
pub fn factor(items: &ItemData, loot: &str, level: i64, kind: &str) -> f64 {
    if level == 0 {
        return 1.0;
    }
    items.client_items["items"][loot]["upgrade"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|u| u["type"].as_str() == Some(kind))
        .map(|u| 1.0 + level as f64 * u["percent"].as_f64().unwrap_or(0.0) / 100.0)
        .unwrap_or(1.0)
}

/// `busy(p, tid, drone)`: an upgrade (running or waiting to be collected) targets this item or drone.
pub fn busy(p: &Profile, tid: i64, drone: bool) -> bool {
    let suffix = format!("|{tid}");
    p.d.get("assembly")
        .and_then(|a| a.get("upgrade"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .any(|(k, _)| k.ends_with(&suffix) && k.contains("-drone") == drone)
}

/// `bonus_hour(now)`: the uridium discount while Upgrade Hour runs.
pub fn bonus_hour(cal: &EventCalendar, items: &ItemData, now: f64) -> f64 {
    if cal.is_active("upgrade_hour", now) {
        items.e["upgrade_hour"]["discount"].as_f64().unwrap_or(0.0)
    } else {
        0.0
    }
}
