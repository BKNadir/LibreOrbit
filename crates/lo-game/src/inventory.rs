//! The player's items by lootId in one interface (OpenOrbit's `inventory.py`): what the shop's login counters and the
//! Assembly windows read. Ported so far: the counts (`count`, `client_count`, `free_items`, `spare_ships`), the
//! client-side filter and `missing`; `spend` (the purchases) comes with the shop.

use crate::bundles::Msg;
use crate::items::ItemData;
use lo_core::settings::truthy;
use lo_save::Profile;
use lo_save::hangar::{num, py_str};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// `currency_credits` / `currency_uridium` -> the pilot field (`CURRENCY`).
const CURRENCY: [(&str, &str); 2] = [
    ("currency_credits", "credits"),
    ("currency_uridium", "uridium"),
];
const ITEM_PREFIXES: [&str; 3] = ["equipment_", "drone_", "pet_"];

/// `client_item_ok(loot)`: whether the item may go to the client's inventory (ores and ItemTypes without a stack limit
/// throw in the client's Assembly index).
pub fn client_item_ok(items: &ItemData, loot: &str) -> bool {
    if loot.starts_with("resource_ore_") {
        return false;
    }
    let c = items.client_items["items"].get(loot).filter(|v| truthy(v));
    if loot.starts_with("ship_")
        && let Some(c) = c
    {
        return ["slots", "selling", "equippable", "stack"]
            .iter()
            .any(|k| c.get(*k).is_some());
    }
    !c.is_some_and(|c| {
        loot.starts_with("resource_")
            && c.get("class_name").and_then(Value::as_str) == Some("ItemType")
            && c.get("stack").is_none()
    })
}

/// `client_filter(msgs)`: drops the inventory updates that would break the client's inventory.
pub fn client_filter(items: &ItemData, msgs: Vec<Msg>) -> Vec<Msg> {
    if !msgs.iter().any(|(n, _)| n == "InventoryItemUpdatedCommand") {
        return msgs;
    }
    msgs.into_iter()
        .filter(|(n, f)| {
            n != "InventoryItemUpdatedCommand"
                || f.get("item")
                    .and_then(|i| i.get("lootId"))
                    .and_then(Value::as_str)
                    .is_none_or(|loot| client_item_ok(items, loot))
        })
        .collect()
}

/// The Astral run's loan: (ship ids, item ids) that are not the player's to spend (`on_loan`).
fn on_loan(p: &Profile) -> (HashSet<String>, HashSet<i64>) {
    let run =
        p.d.get("pve")
            .and_then(|x| x.get("astral"))
            .and_then(|x| x.get("run"));
    let mut ships = HashSet::new();
    if let Some(sid) = run.and_then(|r| r.get("sid")).filter(|v| truthy(v)) {
        ships.insert(py_str(sid));
    }
    if run.and_then(|r| r.get("inside")).is_some_and(truthy)
        && let Some(active) = run
            .and_then(|r| r.get("backup"))
            .and_then(|b| b.get("active"))
            .filter(|v| !v.is_null())
    {
        ships.insert(py_str(active));
    }
    let mut items = HashSet::new();
    for key in ["items", "inventory"] {
        for v in run
            .and_then(|r| r.get(key))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(n) = num(v) {
                items.insert(n as i64);
            }
        }
    }
    (ships, items)
}

/// `free_items(p, loot)`: unequipped item instances not being upgraded or rented, lowest upgrade level first.
pub fn free_items(p: &Profile, loot: &str) -> Vec<i64> {
    let equipped = p.equipped_ids();
    let rented = on_loan(p).1;
    let levels = p.d.get("upgrade_level");
    let mut ids: Vec<i64> = p.d["items"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, l)| l.as_str() == Some(loot))
        .filter_map(|(i, _)| i.parse::<i64>().ok())
        .filter(|i| {
            !equipped.contains(i) && !rented.contains(i) && !crate::upgrades::busy(p, *i, false)
        })
        .collect();
    ids.sort_by_key(|i| {
        let lv = levels
            .and_then(|m| m.get(i.to_string()))
            .and_then(num)
            .unwrap_or(0.0);
        (lv as i64, *i)
    });
    ids
}

/// Ships of this type that can be spent: inactive, not rented or parked by an Astral run (`spare_ships`).
pub fn spare_ships(p: &Profile, loot: &str) -> Vec<String> {
    let loan = on_loan(p).0;
    let active = py_str(&p.d["active_ship"]);
    p.d["ships"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(sid, s)| {
            s.get("lootId").and_then(Value::as_str) == Some(loot)
                && sid.as_str() != active.as_str()
                && !loan.contains(*sid)
        })
        .map(|(sid, _)| sid.clone())
        .collect()
}

/// `count(p, loot)`: the amount the inventory holds of an item, by store.
pub fn count(items: &ItemData, p: &Profile, loot: &str) -> i64 {
    if let Some((_, field)) = CURRENCY.iter().find(|(k, _)| *k == loot) {
        return p.d["pilot"].get(*field).and_then(num).unwrap_or(0.0) as i64;
    }
    if let Some(t) = items.ores.get(loot) {
        return p.ore_count(*t) as i64;
    }
    if loot == "resource_logfile" {
        return p
            .d
            .get("gates")
            .and_then(|g| g.get("log_disk"))
            .and_then(num)
            .unwrap_or(0.0) as i64;
    }
    if loot.starts_with("ammunition_") {
        return p.ammo(loot) as i64;
    }
    if loot.starts_with("tech_") {
        return p
            .d
            .get("technology")
            .and_then(|t| t.get(loot))
            .and_then(num)
            .unwrap_or(0.0) as i64;
    }
    if ITEM_PREFIXES.iter().any(|pre| loot.starts_with(pre)) {
        return free_items(p, loot).len() as i64;
    }
    if loot.starts_with("ship_") {
        return spare_ships(p, loot).len() as i64;
    }
    p.resource(loot) as i64
}

/// `client_count(p, loot)`: the amount the client's Assembly counter shows (ships include the active one).
pub fn client_count(items: &ItemData, p: &Profile, loot: &str) -> i64 {
    if loot.starts_with("ship_") {
        return p.d["ships"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, s)| s.get("lootId").and_then(Value::as_str) == Some(loot))
            .count() as i64;
    }
    count(items, p, loot)
}

/// `missing(p, need)`: the shortfalls, including unspendable items (none are unspendable here).
pub fn missing(
    items: &ItemData,
    p: &Profile,
    need: &BTreeMap<String, i64>,
) -> BTreeMap<String, i64> {
    need.iter()
        .filter_map(|(loot, n)| {
            let have = count(items, p, loot);
            (have < *n).then_some((loot.clone(), *n - have))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lo_core::GameData;
    use serde_json::json;
    use std::path::Path;

    fn items() -> ItemData {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        ItemData::load(&GameData::new(dir.canonicalize().expect("data"), None)).expect("items")
    }

    #[test]
    fn counts_by_store() {
        let items = items();
        let ore = items
            .ores
            .iter()
            .find(|(_, t)| **t == 0)
            .map(|(l, _)| l.clone())
            .expect("an ore of type 0");
        let p = Profile::from_value(
            "x.json",
            json!({
                "pilot": {"credits": 100, "uridium": 5},
                "ores": [{"oreType": {"typeValue": 0}, "count": 7}],
                "ammunition": {"ammunition_rocketlauncher_ubr-100": 3},
                "technology": {"tech_test": 2},
                "other_items": {"resource_collectable_unstable-shard": 4},
                "items": {}, "ships": {}, "active_ship": "1",
            }),
        );
        assert_eq!(count(&items, &p, "currency_credits"), 100);
        assert_eq!(count(&items, &p, "currency_uridium"), 5);
        assert_eq!(count(&items, &p, &ore), 7);
        assert_eq!(count(&items, &p, "resource_logfile"), 0);
        assert_eq!(count(&items, &p, "ammunition_rocketlauncher_ubr-100"), 3);
        assert_eq!(count(&items, &p, "tech_test"), 2);
        assert_eq!(count(&items, &p, "resource_collectable_unstable-shard"), 4);
    }

    #[test]
    fn equipped_items_are_not_free() {
        let items = items();
        let p = Profile::from_value(
            "x.json",
            json!({
                "items": {"10": "equipment_weapon_laser_lf-3", "11": "equipment_weapon_laser_lf-3"},
                "ships": {"1": {"lootId": "ship_goliath", "hangarId": 1, "configs": {"1": {"laser": [10]}}}},
                "active_ship": "1",
            }),
        );
        assert_eq!(free_items(&p, "equipment_weapon_laser_lf-3"), vec![11]);
        assert_eq!(count(&items, &p, "equipment_weapon_laser_lf-3"), 1);
    }

    #[test]
    fn ships_count_with_and_without_the_active_one() {
        let items = items();
        let p = Profile::from_value(
            "x.json",
            json!({
                "ships": {"1": {"lootId": "ship_goliath"}, "2": {"lootId": "ship_goliath"}},
                "active_ship": "1", "items": {},
            }),
        );
        assert_eq!(count(&items, &p, "ship_goliath"), 1);
        assert_eq!(client_count(&items, &p, "ship_goliath"), 2);
    }

    #[test]
    fn client_inventory_filter() {
        let items = items();
        assert!(!client_item_ok(&items, "resource_ore_prometium"));
        assert!(client_item_ok(&items, "equipment_weapon_laser_lf-3"));
        let msgs = vec![
            (
                "InventoryItemUpdatedCommand".to_string(),
                json!({"item": {"lootId": "resource_ore_prometium"}}),
            ),
            (
                "InventoryItemUpdatedCommand".to_string(),
                json!({"item": {"lootId": "equipment_weapon_laser_lf-3"}}),
            ),
        ];
        assert_eq!(client_filter(&items, msgs).len(), 1);
    }
}
