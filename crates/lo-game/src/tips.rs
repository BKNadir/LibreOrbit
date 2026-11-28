//! The hints of `tips.py`: the one-time hint window a purchase opens (the client's `HintWindowAddComand`).
//! Each hint is shown once (the profile's `tips_shown`); those the player closed (`hints_closed`) do not reopen,
//! and the panel's `hints` setting turns them all off.

use crate::bundles::Msg;
use lo_core::settings::Settings;
use lo_save::Profile;
use serde_json::{Value, json};

pub const SHIP_REPAIR: i64 = 0;
pub const SKYLAB: i64 = 1;
pub const PVP_WARNING: i64 = 2;
pub const THE_SHOP: i64 = 3;
pub const CHANGING_SHIPS: i64 = 4;
pub const INSTALLING_NEW_EQUIPMENT: i64 = 5;
pub const JUMP_GATES: i64 = 6;
pub const PREPARE_BATTLE: i64 = 7;
pub const GET_MORE_AMMO: i64 = 8;
pub const BOOST_YOUR_EQUIP: i64 = 9;
pub const SELL_RESOURCE: i64 = 10;
pub const WEALTHY_FAMOUS: i64 = 11;
pub const EQUIP_YOUR_ROCKETS: i64 = 17;
pub const ATTACK: i64 = 19;
pub const FULL_CARGO: i64 = 21;
pub const SECOND_CONFIGURATION: i64 = 22;
pub const ITEM_UPGRADE: i64 = 23;
pub const GALAXY_GATE: i64 = 24;
pub const SKILL_TREE: i64 = 25;
pub const TECH_FACTORY: i64 = 26;
pub const PALLADIUM: i64 = 28;
pub const AUCTION_HOUSE: i64 = 29;
pub const ROCKET_LAUNCHER: i64 = 30;
pub const EXTRA_CPU: i64 = 31;
pub const SHIP_DESIGN: i64 = 32;
pub const ORE_TRANSFER: i64 = 35;
pub const PRO_ACTION_BAR_INFO: i64 = 37;
pub const ASSEMBLY: i64 = 39;
/// The types the client knows (`HintSystemContentProvider`); 15 (`CONFIG_SWITCH`) is not in its dictionary.
pub const CLIENT_TYPES: [i64; 39] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39,
];
/// The sound of the hint in the recording.
pub const SOUND: i64 = 132;

/// The invitation hints by level (`LEVELS`).
pub const LEVELS: [(i64, &[i64]); 9] = [
    (2, &[THE_SHOP, PREPARE_BATTLE]),
    (3, &[BOOST_YOUR_EQUIP]),
    (4, &[GALAXY_GATE, PRO_ACTION_BAR_INFO]),
    (5, &[SECOND_CONFIGURATION, EXTRA_CPU, AUCTION_HOUSE]),
    (6, &[SKILL_TREE, SKYLAB]),
    (7, &[ROCKET_LAUNCHER, ITEM_UPGRADE]),
    (8, &[TECH_FACTORY, ASSEMBLY, ORE_TRANSFER]),
    (10, &[SHIP_DESIGN]),
    (12, &[PALLADIUM]),
];

/// `owned_items`: the lootIds in the inventory.
fn owned_items(p: &Profile) -> Vec<String> {
    p.d["items"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, v)| v.as_str().map(str::to_string))
        .collect()
}

/// `used`: whether the feature is already in use (the invitation hint is unnecessary).
pub fn used(p: &Profile, kind: i64) -> bool {
    let items = owned_items(p);
    let any = |f: &dyn Fn(&str) -> bool| items.iter().any(|i| f(i));
    if kind == EXTRA_CPU {
        return any(&|i| i.starts_with("equipment_extra_cpu_"));
    }
    if kind == ROCKET_LAUNCHER {
        return any(&|i| i.starts_with("equipment_weapon_rocketlauncher_"));
    }
    if kind == SHIP_DESIGN {
        return p.d["ships"]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(_, s)| {
                s.get("designs")
                    .and_then(Value::as_array)
                    .is_some_and(|d| !d.is_empty())
            });
    }
    if kind == GALAXY_GATE {
        return p
            .d
            .get("gates")
            .and_then(|g| g.get("gates"))
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .any(|(_, g)| {
                g.get("parts").is_some_and(lo_core::settings::truthy)
                    || g.get("done").is_some_and(lo_core::settings::truthy)
            });
    }
    false
}

/// `for_purchase`: an item bought from the shop -> hint type or `None`.
pub fn for_purchase(p: &Profile, loot: &str, first_equipment: bool) -> Option<i64> {
    if loot.starts_with("ship_")
        && !loot.contains("_design_")
        && p.d["ships"].as_object().map_or(0, serde_json::Map::len) >= 2
    {
        return Some(CHANGING_SHIPS);
    }
    if first_equipment {
        return Some(INSTALLING_NEW_EQUIPMENT);
    }
    None
}

/// `Hints.show`: a hint once -> `[HintWindowAddComand]`, or empty (already shown, closed, unknown to the client,
/// or off in the panel).
pub fn show(settings: &Settings, p: &mut Profile, kind: i64, log: &dyn Fn(&str)) -> Vec<Msg> {
    if !CLIENT_TYPES.contains(&kind) || !settings.switch("hints") {
        return Vec::new();
    }
    let shown = p.d.get("tips_shown").and_then(Value::as_array);
    if shown.is_some_and(|a| a.iter().any(|x| x.as_i64() == Some(kind)))
        || p.d
            .get("hints_closed")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|x| x.as_i64() == Some(kind)))
    {
        return Vec::new();
    }
    p.d.as_object_mut()
        .expect("profile")
        .entry("tips_shown")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("tips_shown")
        .push(json!(kind));
    p.mark_dirty();
    log(&format!("   hint: {kind}"));
    vec![(
        "HintWindowAddComand".to_string(),
        json!({
            "paymentLink": "",
            "visibility": 0,
            "addToList": true,
            "openedFromArchive": false,
            "soundModule": {"_": "SoundTriggerModule", "playSound": true, "soundId": SOUND},
            "window": {"_": "HintWindowModule", "content": kind},
        }),
    )]
}

/// `Hints.level`: the first invitation hint up to that level that was not shown (one window at a time).
pub fn level(settings: &Settings, p: &mut Profile, lv: i64, log: &dyn Fn(&str)) -> Vec<Msg> {
    for (at, kinds) in LEVELS {
        if at > lv {
            break;
        }
        for kind in kinds {
            let shown =
                p.d.get("tips_shown")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|x| x.as_i64() == Some(*kind)));
            if shown || used(p, *kind) {
                continue;
            }
            let msgs = show(settings, p, *kind, log);
            if !msgs.is_empty() {
                return msgs;
            }
        }
    }
    Vec::new()
}

/// `Hints.event_tips`: the running map events' description once per period.
pub fn event_tips(
    settings: &Settings,
    p: &mut Profile,
    specs: &[(String, Value)],
    period: &dyn Fn(&str) -> f64,
    log: &dyn Fn(&str),
) -> Vec<Msg> {
    if !settings.switch("hints") {
        return Vec::new();
    }
    if p.d
        .get("event_notification")
        .and_then(Value::as_object)
        .is_none()
    {
        p.d["event_notification"] = json!({});
    }
    let mut out = Vec::new();
    for (k, section) in specs {
        let text = section
            .get("info")
            .and_then(|i| i.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if text.is_empty() {
            continue;
        }
        if p.d["event_notification"].get(k).and_then(Value::as_f64) == Some(period(k)) {
            continue;
        }
        p.d["event_notification"][k] = json!(period(k));
        p.mark_dirty();
        out.push((
            "NormalTipsCommand".to_string(),
            json!({"messageKey": format!("{text}_event_description")}),
        ));
        log(&format!("   event notification: {k}"));
    }
    out
}
