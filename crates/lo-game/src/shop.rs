//! The shop's login counters and item builders (OpenOrbit's `shop.py`: `item_id`, `inv_item`, `drone_item`,
//! `drone_msgs`, `count_msgs`). The catalogue, the purchases, the hangar and the lab come next; the particle cannons
//! (`particle.py`) are not ported, so their `star` is 0.

use crate::bundles::Msg;
use crate::inventory;
use crate::items::ItemData;
use crate::upgrades;
use lo_core::GameData;
use lo_core::settings::Settings;
use lo_save::Profile;
use lo_save::hangar::num;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The shop data the login counters read: the recorded hangar item ids and the Assembly recipes' materials.
pub struct Shop {
    /// lootId -> itemid of the recorded hangar list (`tpl_ids`).
    pub tpl_ids: HashMap<String, i64>,
    /// The Assembly recipes' materials (`ASM.INGREDIENTS`).
    pub assembly_ingredients: HashSet<String>,
}

impl Shop {
    pub fn load(data: &GameData) -> Result<Shop, String> {
        let responses = data.raw("defaults/responses.json").unwrap_or(Value::Null);
        let mut tpl_ids = HashMap::new();
        for e in responses["HangarListRequest"]
            .as_array()
            .into_iter()
            .flatten()
        {
            for m in e["response"].as_array().into_iter().flatten() {
                if m["_m"] != "HangarShipsCommand" {
                    continue;
                }
                for pack in m["items"].as_array().into_iter().flatten() {
                    for it in pack["items"].as_array().into_iter().flatten() {
                        if let (Some(loot), Some(id)) =
                            (it["lootId"].as_str(), it["itemid"].as_i64())
                        {
                            tpl_ids.entry(loot.to_string()).or_insert(id);
                        }
                    }
                }
            }
        }
        let recipes = data
            .raw("recipes.json")
            .map_err(|e| format!("recipes.json: {e}"))?;
        let mut assembly_ingredients = HashSet::new();
        for r in recipes["recipes"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, r)| r)
        {
            for (loot, _) in r["parts"].as_object().into_iter().flatten() {
                assembly_ingredients.insert(loot.clone());
            }
        }
        Ok(Shop {
            tpl_ids,
            assembly_ingredients,
        })
    }

    /// `item_id`: the recorded id, otherwise the one derived from the lootId (`p.item_id`).
    pub fn item_id(&self, p: &Profile, loot: &str) -> i64 {
        if let Some(id) = p.d.get("item_id").and_then(|m| m.get(loot)).and_then(num) {
            return id as i64;
        }
        if let Some(id) = self.tpl_ids.get(loot) {
            return *id;
        }
        900_000_000 + (crc32fast::hash(loot.as_bytes()) as i64 % 90_000_000)
    }

    /// `hangar_id`: the active ship's hangar.
    pub fn hangar_id(&self, p: &Profile) -> i64 {
        p.ship(None).get("hangarId").and_then(num).unwrap_or(0.0) as i64
    }

    /// `discount()`: the uridium discount (Premium 5% for everyone, plus Shop Discount while it runs), rounded to 4 places.
    pub fn discount(&self, items: &ItemData, p: &Profile, now: f64) -> f64 {
        let m = &items.e["shop_discount"];
        let premium = m["premium_rate"].as_f64().unwrap_or(0.0);
        let running = p.d.get("shop_discount").and_then(num).unwrap_or(0.0) > now;
        let ratio = if running {
            m["ratio"].as_f64().unwrap_or(0.0)
        } else {
            0.0
        };
        format!("{:.4}", premium + ratio)
            .parse::<f64>()
            .unwrap_or(premium + ratio)
    }

    /// `inv_item`: an inventory item update (`InventoryItemUpdatedCommand`).
    pub fn inv_item(
        &self,
        p: &Profile,
        iid: i64,
        loot: &str,
        amount: i64,
        hangar: i64,
        level: Option<i64>,
    ) -> Msg {
        let owned = p.d["items"].get(iid.to_string()).is_some();
        let lv = level.unwrap_or_else(|| {
            if owned {
                upgrades::item_level(p, iid)
            } else {
                0
            }
        });
        let item = json!({
            "upgradeLevel": lv,
            "lootId": loot,
            "amount": amount,
            "itemId": iid,
            // `star` comes from the particle cannons' state (`particle.py`), not ported yet
            "star": 0,
            "isNew": false,
            "hangarId": hangar,
            "extAttributes": [],
            "inventoryItemAttributes": [],
            "_": "InventoryItemModule",
        });
        (
            "InventoryItemUpdatedCommand".to_string(),
            json!({"item": item}),
        )
    }

    /// `drone_item`: a drone as an inventory item (its level as attribute 1).
    pub fn drone_item(&self, p: &Profile, x: &Value) -> Msg {
        let uid = x["uid"].as_i64().unwrap_or(0);
        let loot = x["lootId"].as_str().unwrap_or("");
        let (name, mut f) = self.inv_item(
            p,
            uid,
            loot,
            1,
            self.hangar_id(p),
            Some(upgrades::drone_level(x)),
        );
        if let Some(item) = f.get_mut("item").and_then(Value::as_object_mut) {
            item.insert(
                "inventoryItemAttributes".into(),
                json!([{"key": 1, "value": x["level"].to_string(), "_": "InventoryItemAttributeModule"}]),
            );
        }
        (name, f)
    }

    /// `drone_msgs`: the drones in space, "0|n|d|user|formation|type|level|design|appearance…".
    pub fn drone_msgs(&self, items: &ItemData, p: &Profile) -> Vec<Msg> {
        let drones = p.d["drones"].as_array().cloned().unwrap_or_default();
        if drones.is_empty() {
            return Vec::new();
        }
        let designs = &items.e["drone_designs"];
        let rows = &items.e["drones"];
        let look = |x: &Value, slot: &str| -> i64 {
            p.drone_design(x, slot)
                .and_then(|loot| {
                    designs
                        .get(loot.as_str())
                        .and_then(|d| d.get("id"))
                        .and_then(Value::as_i64)
                })
                .unwrap_or(0)
        };
        let body: Vec<String> = drones
            .iter()
            .map(|x| {
                let kind = rows
                    .get(x["lootId"].as_str().unwrap_or(""))
                    .and_then(|r| r["type"].as_i64())
                    .unwrap_or(0);
                let level = x["level"].as_i64().unwrap_or(0);
                format!("{kind}|{level}|{}|{}", look(x, "design"), look(x, "visual"))
            })
            .collect();
        let uid = p.user_id().unwrap_or(0);
        let formation = p.d.get("formation").and_then(num).unwrap_or(0.0) as i64;
        let (name, f) = items.legacy(&format!("0|n|d|{uid}|{formation}|{}", body.join("|")));
        vec![(name.to_string(), f)]
    }

    /// `count_msgs`: the client's item counters at login (`InventoryItemUpdatedCommand`).
    pub fn count_msgs(&self, items: &ItemData, settings: &Settings, p: &Profile) -> Vec<Msg> {
        let no_traits = upgrades::no_traits(items);
        let held: BTreeSet<String> =
            p.d.get("other_items")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter(|(k, v)| {
                    v.as_f64().unwrap_or(0.0) > 0.0
                        && k.starts_with("resource_")
                        && !no_traits.contains(*k)
                })
                .map(|(k, _)| k.clone())
                .collect();
        // the currencies first, then everything else sorted (OpenOrbit's list order)
        let mut loots = vec![
            "currency_credits".to_string(),
            "currency_uridium".to_string(),
        ];
        let mut rest = BTreeSet::new();
        for loot in upgrades::ingredients(items)
            .into_iter()
            .chain(self.assembly_ingredients.iter().cloned())
            .chain(held)
        {
            if loot != "currency_credits" && loot != "currency_uridium" {
                rest.insert(loot);
            }
        }
        loots.extend(rest);
        let free = settings.switch("assembly_free");
        let mut out = Vec::new();
        for loot in loots {
            if loot.starts_with("equipment_")
                || loot.starts_with("drone_")
                || loot.starts_with("recipe_")
            {
                continue;
            }
            let mut n = inventory::client_count(items, p, &loot);
            if free && !loot.starts_with("ship_") {
                n = n.max(1_000_000);
            }
            if n > 0 || loot.starts_with("currency_") {
                out.push(self.inv_item(p, self.item_id(p, &loot), &loot, n, 0, None));
            }
        }
        let hangar = p.hangar_map();
        let mut ids: Vec<i64> = p.d["items"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(i, l)| {
                let loot = l.as_str()?;
                (loot.starts_with("equipment_")
                    || loot.starts_with("drone_designs_")
                    || loot.starts_with("pet_designs_"))
                .then_some(i.parse::<i64>().ok())
                .flatten()
            })
            .collect();
        ids.sort_unstable();
        for iid in ids {
            let loot = p.d["items"]
                .get(iid.to_string())
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            out.push(self.inv_item(
                p,
                iid,
                &loot,
                1,
                hangar.get(&iid).copied().unwrap_or(0),
                None,
            ));
        }
        for x in p.d["drones"].as_array().into_iter().flatten() {
            out.push(self.drone_item(p, x));
        }
        // Clan Battle Station modules (`cbs`, not ported) add nothing yet.
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn data() -> (Shop, ItemData) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let data = GameData::new(dir.canonicalize().expect("data"), None);
        (
            Shop::load(&data).expect("shop"),
            ItemData::load(&data).expect("items"),
        )
    }

    #[test]
    fn derived_item_ids_are_stable() {
        let (shop, _) = data();
        let p = Profile::from_value("x.json", json!({}));
        let id = shop.item_id(&p, "resource_test");
        assert!((900_000_000..990_000_000).contains(&id));
        assert_eq!(id, shop.item_id(&p, "resource_test"));
        // a recorded id wins
        let p = Profile::from_value("x.json", json!({"item_id": {"resource_test": 42}}));
        assert_eq!(shop.item_id(&p, "resource_test"), 42);
    }

    #[test]
    fn inventory_item_fields() {
        let (shop, _) = data();
        let p = Profile::from_value(
            "x.json",
            json!({"items": {"10": "equipment_weapon_laser_lf-3"}, "upgrade_level": {"10": 3}}),
        );
        let (name, f) = shop.inv_item(&p, 10, "equipment_weapon_laser_lf-3", 1, 0, None);
        assert_eq!(name, "InventoryItemUpdatedCommand");
        assert_eq!(f["item"]["upgradeLevel"], 3);
        assert_eq!(f["item"]["itemId"], 10);
        assert_eq!(f["item"]["star"], 0);
        assert_eq!(f["item"]["isNew"], false);
    }

    #[test]
    fn drones_in_space() {
        let (shop, items) = data();
        let p = Profile::from_value(
            "x.json",
            json!({
                "pilot": {"userId": 7}, "formation": 0,
                "drones": [{"uid": 9, "lootId": "drone_flax", "level": 2}],
                "items": {"5": "drone_designs_havoc"},
                "ships": {"1": {"lootId": "ship_goliath", "active_config": "1",
                                "drone_design": {"1": {"9": {"design": 5}}}}},
                "active_ship": "1",
            }),
        );
        let msgs = shop.drone_msgs(&items, &p);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].0, "LegacyModule");
        assert_eq!(msgs[0].1["message"], "0|n|d|7|0|1|2|1|0");
    }
}
