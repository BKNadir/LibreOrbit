//! Xeno Resonators (`resonator.py`), first part: the configuration table, the inventory batches and the refusals of
//! Intensify (upgrade) and of the effect operations. The successes (random ship bonus, effect rolls) come next.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::ship_module::ShipModules;
use crate::shop::Shop;
use lo_core::GameData;
use lo_core::pyrandom::Random;
use lo_save::Profile;
use serde_json::{Value, json};

const BATCH: usize = 100;

pub struct Resonator {
    /// `items_o6.json`'s `resonator`.
    pub d: Value,
}

impl Resonator {
    pub fn load(data: &GameData) -> Result<Resonator, String> {
        let d = data
            .raw("items_o6.json")
            .map_err(|e| format!("items_o6.json: {e}"))?;
        Ok(Resonator {
            d: d["resonator"].clone(),
        })
    }

    pub fn is_item(&self, loot: &str) -> bool {
        self.d["items"].get(loot).is_some()
    }

    fn kind_of(&self, loot: &str) -> Option<&str> {
        self.d["items"].get(loot)?.get("type")?.as_str()
    }

    fn level_of(&self, loot: &str) -> i64 {
        self.d["items"]
            .get(loot)
            .and_then(|v| v.get("level"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }

    pub(crate) fn loot_of(&self, kind: &str, level: i64) -> Option<String> {
        self.d["items"]
            .as_object()?
            .iter()
            .find(|(_, v)| v["type"].as_str() == Some(kind) && v["level"].as_i64() == Some(level))
            .map(|(k, _)| k.clone())
    }

    /// `config_result`: `XenoResonatorConfigResult` (the whole table).
    pub fn config(&self) -> Msg {
        let mut gems: Vec<Value> = Vec::new();
        for (kind, tid) in self.d["kinds"].as_object().into_iter().flatten() {
            let mut levels: Vec<(i64, Value)> = self.d["levels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| Some((r["level"].as_i64()?, r.clone())))
                .collect();
            levels.sort_by_key(|(l, _)| *l);
            let level_mods: Vec<Value> = levels
                .iter()
                .map(|(lv, r)| {
                    json!({
                        "_": "XenoResonatorLevelConfigModule",
                        "level": lv,
                        "lootId": self.loot_of(kind, *lv),
                        "damageBasisPoints": r["damage_bp"],
                        "effectChanceBasisPoints": r["effect_chance_bp"],
                        "upgradeSuccessBasisPoints": r["upgrade_success_bp"],
                    })
                })
                .collect();
            let effects: Vec<Value> = self.d["effects"][kind]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| {
                    json!({
                        "_": "XenoResonatorEffectConfigModule",
                        "effect": e["effect"],
                        "weight": e["weight"],
                        "maxLv": e["max_level"],
                        "values": e["values"],
                        "materialLootId": e["material"],
                    })
                })
                .collect();
            gems.push(json!({
                "_": "XenoResonatorGemConfigModule",
                "type": tid,
                "levels": level_mods,
                "effects": effects,
            }));
        }
        (
            "XenoResonatorConfigResult".to_string(),
            json!({"status": 1, "gems": gems}),
        )
    }

    /// `resonators(p)`: the item ids of the resonators in the inventory, sorted.
    fn resonators(&self, p: &Profile) -> Vec<i64> {
        let mut ids: Vec<i64> = p.d["items"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, l)| l.as_str().is_some_and(|l| self.is_item(l)))
            .filter_map(|(i, _)| i.parse().ok())
            .collect();
        ids.sort_unstable();
        ids
    }

    /// `inventory`: `XenoResonatorInventoryResult` batches (at most 100 each).
    #[allow(clippy::too_many_arguments)]
    pub fn inventory(
        &self,
        shop: &Shop,
        items: &ItemData,
        modules: &ShipModules,
        p: &mut Profile,
        rng: &mut Random,
    ) -> Vec<Msg> {
        let hm = p.hangar_map();
        let rows: Vec<Value> = self
            .resonators(p)
            .into_iter()
            .map(|iid| {
                let loot = p.d["items"][iid.to_string()]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                shop.hangar_item(
                    items,
                    modules,
                    p,
                    rng,
                    iid,
                    &loot,
                    1,
                    hm.get(&iid).copied().unwrap_or(0),
                    None,
                )
            })
            .collect();
        let n = rows.len().div_ceil(BATCH).max(1);
        (0..n)
            .map(|k| {
                (
                    "XenoResonatorInventoryResult".to_string(),
                    json!({
                        "status": 1,
                        "batchIndex": k,
                        "batchCount": n,
                        "items": rows[k * BATCH..((k + 1) * BATCH).min(rows.len())].to_vec(),
                    }),
                )
            })
            .collect()
    }

    /// `upgrade`: Intensify; only the invalid-main and invalid-materials refusals are ported.
    pub fn upgrade(&self, p: &mut Profile, f: &Value, log: &dyn Fn(&str)) -> Option<Vec<Msg>> {
        let main = f.get("mainItemId").and_then(Value::as_i64).unwrap_or(0);
        let result = |st: i64, old: i64, new: i64, used: Vec<f64>| {
            (
                "XenoResonatorUpgradeResult".to_string(),
                json!({"status": st, "mainItemId": main, "oldLevel": old, "newLevel": new,
                       "consumedItemIds": used}),
            )
        };
        let loot = p.d["items"]
            .get(main.to_string())
            .and_then(Value::as_str)
            .unwrap_or("");
        let equipped = p.equipped_ids();
        let free = p.d["items"].get(main.to_string()).is_some() && !equipped.contains(&main);
        if !self.is_item(loot) || !free {
            log(&format!(
                "   Xeno Intensify: main {main} is not a free resonator"
            ));
            return Some(vec![result(3, 0, 0, Vec::new())]);
        }
        let kind = self.kind_of(loot).unwrap_or("").to_string();
        let lv = self.level_of(loot);
        let mats: Vec<i64> = f
            .get("materialItemIds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        let mut seen: Vec<i64> = Vec::new();
        for m in mats {
            if !seen.contains(&m) {
                seen.push(m);
            }
        }
        let count = self.d["material_count"].as_i64().unwrap_or(0);
        let ok = |i: i64| {
            i != main
                && p.d["items"].get(i.to_string()).is_some()
                && p.d["items"][i.to_string()].as_str() == Some(loot)
                && !equipped.contains(&i)
        };
        let target = lv + 1;
        let has_level = self.d["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["level"].as_i64() == Some(target));
        if !has_level || seen.len() as i64 != count || !seen.iter().all(|i| ok(*i)) {
            log(&format!(
                "   Xeno Intensify: invalid materials {seen:?} for {loot}"
            ));
            return Some(vec![result(3, lv, lv, Vec::new())]);
        }
        // The successful Intensify (the 10,000th chance roll and the effect gain) is not ported yet.
        let _ = kind;
        None
    }

    /// `effect`: Activate / Select / Calibrate; the item's refusals are ported.
    pub fn effect(&self, p: &mut Profile, f: &Value) -> Option<Vec<Msg>> {
        let iid = f.get("itemId").and_then(Value::as_i64).unwrap_or(0);
        let op = f.get("operation").and_then(Value::as_i64).unwrap_or(0);
        let result = |st: i64, e: i64, t: i64| {
            (
                "XenoResonatorEffectResult".to_string(),
                json!({"status": st, "operation": op, "itemId": iid, "effect": e, "effectLevel": t}),
            )
        };
        let loot = p.d["items"]
            .get(iid.to_string())
            .and_then(Value::as_str)
            .unwrap_or("");
        if !self.is_item(loot) {
            return Some(vec![result(2, 0, 0)]);
        }
        let max_level = self.d["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r["level"].as_i64())
            .max()
            .unwrap_or(0);
        if self.level_of(loot) < max_level {
            return Some(vec![result(3, 0, 0)]);
        }
        if p.equipped_ids().contains(&iid) {
            return Some(vec![result(4, 0, 0)]);
        }
        // The operations themselves (chips, attributes) are not ported yet.
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        shop: &Shop,
        items: &ItemData,
        modules: &ShipModules,
        p: &mut Profile,
        rng: &mut Random,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        match name {
            "XenoResonatorConfigRequest" => Some(vec![self.config()]),
            "XenoResonatorInventoryRequest" => Some(self.inventory(shop, items, modules, p, rng)),
            "XenoResonatorUpgradeRequest" => self.upgrade(p, f, log),
            "XenoResonatorEffectRequest" => self.effect(p, f),
            _ => None,
        }
    }
}
