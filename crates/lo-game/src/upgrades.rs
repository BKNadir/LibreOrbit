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

/// `status(key, tid)`: the recipe row's state (`AssemblyRecipe{Build,ReadyToCollect,Available}StatusModule`).
pub fn status(p: &Profile, key: &str, tid: i64, now: f64) -> Value {
    use serde_json::json;
    let b =
        p.d.get("assembly")
            .and_then(|a| a.get("upgrade"))
            .and_then(|u| u.get(format!("{key}|{tid}")));
    if let Some(b) = b {
        let end = b.get("end_time").and_then(num).unwrap_or(0.0);
        let level = b.get("level").and_then(num).unwrap_or(0.0) as i64;
        if now < end {
            return json!({
                "_": "AssemblyRecipeBuildStatusModule", "buildAmount": level,
                "remainingTimeMillis": ((end - now) * 1000.0) as i64, "prevBuildCount": 0,
            });
        }
        return json!({
            "_": "AssemblyRecipeReadyToCollectStatusModule", "prevBuildCount": 0, "buildAmount": level,
        });
    }
    json!({"_": "AssemblyRecipeAvailableStatusModule", "currentBuildCount": 0, "isNew": false})
}

/// `update(key, tid)`: the recipe row the client redraws.
pub fn update(p: &Profile, key: &str, tid: i64, now: f64) -> crate::bundles::Msg {
    (
        "AssemblyRecipeStatusUpdateCommand".to_string(),
        serde_json::json!({"targetItemId": tid, "status": status(p, key, tid, now), "lootId": key}),
    )
}

/// `disassemble`: `DisassemblyRequest {recipeLootId, itemId}`. An upgraded, unequipped item is taken apart; the fee of its
/// level is paid and the negative amounts (materials) come back. The success path needs the inventory updates, the reward
/// and the Xeno Resonator's recycle: it is left unanswered for now (no item can reach a level yet, the Upgrade tab is not ported).
pub fn disassemble(
    items: &ItemData,
    settings: &lo_core::settings::Settings,
    p: &mut Profile,
    f: &Value,
    now: f64,
    log: &dyn Fn(&str),
) -> Vec<crate::bundles::Msg> {
    let key = f
        .get("recipeLootId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let iid = f.get("itemId").and_then(num).unwrap_or(0.0) as i64;
    let known = items.client_items["disassembly"].get(&key);
    let loot = p.d["items"]
        .get(iid.to_string())
        .and_then(Value::as_str)
        .map(str::to_string);
    let in_class = known.is_some_and(|dis| {
        loot.as_deref().is_some_and(|l| {
            dis["items"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|x| x.as_str() == Some(l))
        })
    });
    if !in_class {
        // the fork logs the miss even for a class it does not know; only a known class gets the row back
        log(&format!("   no Disassembly: {key} item {iid}"));
        return if known.is_some() {
            vec![update(p, &key, iid, now)]
        } else {
            Vec::new()
        };
    }
    let dis = known.unwrap_or(&Value::Null);
    let loot = loot.unwrap_or_default();
    if busy(p, iid, false) {
        log(&format!("   no Disassembly: item {iid} is being upgraded"));
        return vec![update(p, &key, iid, now)];
    }
    if p.equipped_ids().contains(&iid) {
        let (n, m) = items.legacy("0|A|STM|msg_cannot_disassemble_equipped_item");
        return vec![(n.to_string(), m), update(p, &key, iid, now)];
    }
    let lv = item_level(p, iid);
    let row = dis["levels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r.get("level").and_then(num) == Some(lv as f64));
    let Some(row) = row else {
        log(&format!(
            "   Disassembly: {loot} level {lv} cannot be disassembled"
        ));
        return vec![update(p, &key, iid, now)];
    };
    // the fee (positive amounts) and what comes back (negative ones), in the row's order
    let mut fee: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    if !settings.switch("assembly_free") {
        for (l, a) in row
            .get("cost")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if a.as_i64().unwrap_or(0) > 0 {
                fee.insert(l.clone(), a.as_i64().unwrap_or(0));
            }
        }
    }
    if !crate::inventory::missing(items, p, &fee).is_empty() {
        log(&format!(
            "   Disassembly: not enough for the fee {{{}}}",
            fee.iter()
                .map(|(l, n)| format!("'{l}': {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        return vec![update(p, &key, iid, now)];
    }
    log("   LibreOrbit: Disassembly success not ported yet, no reply");
    Vec::new()
}

/// `bonus_hour(now)`: the uridium discount while Upgrade Hour runs.
pub fn bonus_hour(cal: &EventCalendar, items: &ItemData, now: f64) -> f64 {
    if cal.is_active("upgrade_hour", now) {
        items.e["upgrade_hour"]["discount"].as_f64().unwrap_or(0.0)
    } else {
        0.0
    }
}
