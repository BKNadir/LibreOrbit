//! Ship modules and unstable modules (OpenOrbit's `ship_module.py`, data `ship_modules.json`).
//!
//! Ported so far: the module data, the unstable module records rolled on first look (the same Python random draws),
//! the login messages (`list_cmd`, the Recycle "don't show again" choice) and the reads the equipment systems use
//! (`slots`, `mods`, `equip_allowed`, `type_taken`, `ship_ids`, `modifiers_str`). The requests of the Restabilize window
//! (`UnstableModule*Request`) come with the shop and the inventory; the particle cannons and breakers (`particle.py`,
//! stage 9b) are not ported yet and contribute no module.

use lo_core::GameData;
use lo_core::pyrandom::Random;
use lo_core::settings::truthy;
use lo_save::Profile;
use lo_save::hangar::{num, py_str};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

/// The moderator ships (`admin_mode.MOD_SHIPS`): never rolled for an unstable module.
const MOD_SHIPS: [&str; 2] = ["ship_admin", "ship_police"];
const SHARD: &str = "resource_collectable_unstable-shard";
const CHIP: &str = "resource_collectable_optigrad-chip";
/// The SPC-XP01/02 experience bonus stops at this level (`XP_MAX_LEVEL`).
const XP_MAX_LEVEL: i64 = 16;
/// Default module slots (`UPGRADE_SLOTS`): 3 on most ships, 4 on Plus ships (the client's ship data).
const UPGRADE_SLOTS: i64 = 3;
/// Probability of the high tier in a two-tier series (`SMALL_CHANCE`).
const SMALL_CHANCE: f64 = 0.2;
/// Probability of drawing ships from the series' preference list (`PRIORITY_CHANCE`).
const PRIORITY_CHANCE: f64 = 0.5;
/// The Salvage cost of every unstable module (`RETAIN`, sorted like Python's `sorted(RETAIN.items())`).
const RETAIN: [(&str, i64); 3] = [
    ("resource_collectable_axion-beam-regulator", 38),
    ("resource_collectable_indoctrineoil", 6),
    ("resource_collectable_salvage-core", 200),
];
/// The main attribute pool per module type (`POOL`).
const POOL_DAMAGE: [&str; 4] = ["damage", "dmg_laser", "dmg_rockets", "dmg_npc"];
const POOL_HP: [&str; 1] = ["hitpoints"];
const POOL_SHIELD: [&str; 1] = ["shield"];
const POOL_SPECIAL: [&str; 5] = [
    "speed",
    "evasion",
    "hitchance_laser",
    "hitchance_rocket",
    "shield_penetration",
];
/// The pool of the 2nd and 3rd attribute (`SECONDARY`).
const SECONDARY: [&str; 12] = [
    "damage",
    "dmg_laser",
    "dmg_rockets",
    "dmg_npc",
    "dmg_pvp",
    "hitpoints",
    "shield",
    "speed",
    "evasion",
    "hitchance_laser",
    "hitchance_rocket",
    "shield_penetration",
];

/// The effect keys of an attribute (`ATTR_KEYS`).
fn attr_keys(attr: &str) -> &'static [&'static str] {
    match attr {
        "damage" => &["laser", "rocket"],
        "dmg_laser" => &["laser"],
        "dmg_rockets" => &["rocket"],
        "dmg_npc" => &["npc"],
        "dmg_pvp" => &["pvp"],
        "hitpoints" => &["hp"],
        "shield" => &["shield"],
        "speed" => &["speed"],
        "evasion" => &["evasion"],
        "hitchance_laser" => &["laser_hit_chance"],
        "hitchance_rocket" => &["rocket_hit_chance"],
        "experience" => &["ep"],
        "honour" => &["honor"],
        "shield_penetration" => &["shield_penetration"],
        _ => &[],
    }
}

fn pool(kind: &str) -> &'static [&'static str] {
    match kind {
        "HP" => &POOL_HP,
        "SHIELD" => &POOL_SHIELD,
        "SPECIAL" => &POOL_SPECIAL,
        _ => &POOL_DAMAGE,
    }
}

/// Python's `round(x, 2)` as a float (the boost values of the recording are whole-number percents anyway).
pub(crate) fn py_round2(x: f64) -> f64 {
    format!("{x:.2}").parse::<f64>().unwrap_or(x)
}

/// `M.get(loot or '', {}).get('type')`.
fn info_type(info: &Value) -> Option<&str> {
    info.get("type").and_then(Value::as_str)
}

/// The module data (`M`, `ITEMS`, `all_ships`).
pub struct ShipModules {
    /// `ship_modules.json` `modules`.
    modules: Value,
    /// `client_items.json` `items`: the ships' slot counts and ids.
    client_items: Value,
    /// `all_ships()`: the server's ships, sorted, without the moderator ships.
    ships: Vec<String>,
}

impl ShipModules {
    pub fn load(data: &GameData) -> Result<ShipModules, String> {
        let modules = data
            .raw("ship_modules.json")
            .map_err(|e| format!("ship_modules.json: {e}"))?;
        let client_items = data
            .raw("client_items.json")
            .map_err(|e| format!("client_items.json: {e}"))?;
        let items = data
            .raw("items.json")
            .map_err(|e| format!("items.json: {e}"))?;
        let mut ships: Vec<String> = items["ships"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .filter(|l| !MOD_SHIPS.contains(&l.as_str()))
            .collect();
        ships.sort();
        Ok(ShipModules {
            modules,
            client_items,
            ships,
        })
    }

    /// `M.get(loot or '', {})`.
    fn info(&self, loot: &str) -> Option<&Value> {
        self.modules["modules"].get(loot)
    }

    /// `unstable(loot)`.
    pub fn unstable(&self, loot: &str) -> bool {
        self.info(loot).and_then(|i| i.get("unstable")).is_some()
    }

    /// `kind(loot)`.
    pub fn kind(&self, loot: &str) -> Option<&str> {
        self.info(loot)
            .and_then(|i| i.get("type"))
            .and_then(Value::as_str)
    }

    /// `MODULE_TYPE_IDS`: the client's module type of a fitted module (1 DAMAGE, 2 HP, 3 SHIELD, 4 SPECIAL).
    pub fn module_type_id(&self, loot: &str) -> Option<i64> {
        let t = self.info(loot)?.get("type")?.as_str()?;
        Some(match t {
            "DAMAGE" => 1,
            "HP" => 2,
            "SHIELD" => 3,
            "SPECIAL" => 4,
            _ => 1,
        })
    }

    /// `slots(ship_loot)`: the ship's module slots (the client's ship data).
    pub fn slots(&self, ship_loot: &str) -> i64 {
        self.client_items["items"]
            .get(ship_loot)
            .and_then(|i| i.get("slots"))
            .filter(|s| truthy(s))
            .and_then(|s| s.get("ship_upgrades"))
            .and_then(num)
            .map_or(UPGRADE_SLOTS, |n| n as i64)
    }

    /// `restab(loot)`: the series' refund, reroll charge and number of rights.
    fn restab(&self, loot: &str) -> Value {
        self.info(loot)
            .and_then(|i| i.get("unstable"))
            .and_then(|u| u.get("restabilize"))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `pick_value(unstable, attr, rng)`.
    fn pick_value(&self, unstable: &Value, attr: &str, rng: &mut Random) -> f64 {
        let interval = &unstable["interval"];
        let a = interval
            .get("attribute")
            .and_then(|m| m.get(attr))
            .filter(|v| truthy(v))
            .unwrap_or(interval);
        let small = a.get("lowercase").is_some_and(truthy) && rng.random() < SMALL_CHANCE;
        let range = a.get(if small { "lowercase" } else { "caps" });
        let lo = range.and_then(|r| r.get(0)).and_then(num).unwrap_or(0.0) as i64;
        let hi = range.and_then(|r| r.get(1)).and_then(num).unwrap_or(0.0) as i64;
        rng.randint(lo, hi) as f64 / 100.0
    }

    /// `roll(loot, rng)`: an unstable module's attributes and ships.
    pub fn roll(&self, loot: &str, rng: &mut Random) -> Value {
        let info = &self.modules["modules"][loot];
        let u = &info["unstable"];
        let main = *rng.choice(pool(info_type(info).unwrap_or("DAMAGE")));
        let mut vals = vec![json!([main, self.pick_value(u, main, rng)])];
        // Python draws k first (the argument of sample), then samples; the pool is SECONDARY without the main attribute.
        let k = *rng
            .choices(&[0i64, 1, 2], &[6.0, 3.0, 1.0], 1)
            .first()
            .unwrap_or(&0) as usize;
        let candidates: Vec<&str> = SECONDARY.iter().copied().filter(|a| *a != main).collect();
        let max_attr = u["interval"]["caps"].get(1).and_then(num).unwrap_or(1.0) as i64;
        for a in rng.sample(&candidates, k.min(candidates.len())) {
            vals.push(json!([a, rng.randint(1, max_attr.min(3)) as f64 / 100.0]));
        }
        rng.shuffle(&mut vals);
        let strings = |key: &str| -> Vec<String> {
            u.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        let pref = strings("preference");
        let exclude = strings("exclude");
        let rest: Vec<String> = self
            .ships
            .iter()
            .filter(|s| !pref.contains(s) && !exclude.contains(s))
            .cloned()
            .collect();
        let count = *rng.choice(&[1i64, 1, 2, 3]);
        let mut picks: Vec<String> = Vec::new();
        for _ in 0..count {
            let from_pref = !pref.is_empty() && rng.random() < PRIORITY_CHANCE;
            let source = if from_pref { &pref } else { &rest };
            let mut drawn: Vec<&String> = source.iter().filter(|s| !picks.contains(s)).collect();
            if drawn.is_empty() {
                drawn = rest
                    .iter()
                    .chain(pref.iter())
                    .filter(|s| !picks.contains(s))
                    .collect();
            }
            picks.push(rng.choice(&drawn).to_string());
        }
        picks.sort();
        json!({"attribute": vals, "ships": picks})
    }

    /// `state(p, iid)`: an unstable module instance's record, rolled on first look (and capped to the series' rights).
    pub fn state(&self, p: &mut Profile, iid: &str, rng: &mut Random) -> Option<Value> {
        // `p.d.setdefault('unstable', {})`: created even when no record follows, without marking the profile changed.
        if p.d.get("unstable").is_none()
            && let Some(d) = p.d.as_object_mut()
        {
            d.insert("unstable".into(), json!({}));
        }
        let loot = p.d["items"]
            .get(iid)
            .and_then(Value::as_str)
            .map(str::to_string);
        let (record, right) = {
            let current = p.d["unstable"].get(iid).cloned();
            let unstable = loot.as_deref().filter(|l| self.unstable(l));
            match (current, unstable) {
                (None, Some(loot)) => {
                    let mut r = self.roll(loot, rng);
                    r.as_object_mut()
                        .expect("rolled record")
                        .insert("right".into(), self.restab(loot)["right"].clone());
                    (Some(r), true)
                }
                (Some(mut rec), Some(loot)) => {
                    let max = self.restab(loot)["right"].as_i64().unwrap_or(0);
                    if rec["right"].as_i64().unwrap_or(0) > max {
                        rec["right"] = json!(max);
                        (Some(rec), true)
                    } else {
                        (Some(rec), false)
                    }
                }
                (rec, None) => (rec, false),
            }
        };
        if right {
            if let Some(rec) = &record
                && let Some(d) = p.d["unstable"].as_object_mut()
            {
                d.insert(iid.to_string(), rec.clone());
            }
            p.mark_dirty();
        }
        record
    }

    /// `module_msg(p, iid)`: the Restabilize window's row.
    pub fn module_msg(&self, p: &mut Profile, iid: i64, rng: &mut Random) -> Option<Value> {
        let id = iid.to_string();
        let rec = self.state(p, &id, rng)?;
        let loot = p.d["items"].get(&id).and_then(Value::as_str)?.to_string();
        let r = self.restab(&loot);
        let retain: Vec<Value> = RETAIN
            .iter()
            .map(|(l, n)| json!({"_": "LootModule", "lootId": l, "amount": n, "modifier": ""}))
            .collect();
        let attributes: Vec<Value> = rec["attribute"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| {
                json!({
                    "_": "UnstableAttributeModule",
                    "attribute": a.get(0).cloned().unwrap_or(Value::Null),
                    "boostValue": py_round2(a.get(1).and_then(num).unwrap_or(0.0) * 100.0),
                })
            })
            .collect();
        Some(json!({
            "_": "UnstableModuleModule",
            "recycleReturns": r.get("refund").cloned().unwrap_or(Value::Null),
            "rerollsMax": r.get("right").cloned().unwrap_or(Value::Null),
            "rerollCost": r.get("charge").cloned().unwrap_or(Value::Null),
            "rerollsLeft": rec.get("right").cloned().unwrap_or(Value::Null),
            "retainCost": retain,
            "attributes": attributes,
            "shipDesigns": rec.get("ships").cloned().unwrap_or(json!([])),
            "itemId": iid,
            "lootId": loot,
        }))
    }

    /// `shard_cmd(p)`: the shards and chips left.
    pub fn shard_cmd(&self, p: &Profile) -> Value {
        json!({"_": "UnstableModulesShardCommand", "chipLeft": resource_value(p, CHIP), "shardsLeft": resource_value(p, SHARD)})
    }

    /// `list_cmd(p)`: every unstable module in the inventory (`resetUI` follows `reset`). The particle cannons and
    /// breakers (`particle.py` `modules`, stage 9b) are not ported and add nothing yet.
    pub fn list_cmd(&self, p: &mut Profile, rng: &mut Random) -> (String, Value) {
        let mut ids: Vec<i64> = p.d["items"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, l)| l.as_str().is_some_and(|l| self.unstable(l)))
            .filter_map(|(i, _)| i.parse().ok())
            .collect();
        ids.sort_unstable();
        let all: Vec<Value> = ids
            .into_iter()
            .filter_map(|i| self.module_msg(p, i, rng))
            .collect();
        (
            "UnstableModulesListCommand".to_string(),
            json!({
                "_": "UnstableModulesListCommand",
                "allModules": all,
                "resetUI": false,
                "isDiscountRunning": false,
                "shardCommand": self.shard_cmd(p),
            }),
        )
    }

    /// The Recycle window's saved choice (`RerollWindowSettingsModule` in `game.py`).
    pub fn reroll_popup(&self, p: &Profile) -> bool {
        p.d.get("reroll_settings")
            .and_then(|s| s.get("rerollPopupSettings"))
            .is_some_and(truthy)
    }

    /// `ship_ids(loots)`: the hangar tooltip's ship list (comma-separated `uid`s).
    pub fn ship_ids(&self, loots: &[String]) -> String {
        loots
            .iter()
            .filter_map(|l| {
                self.client_items["items"]
                    .get(l)
                    .and_then(|i| i.get("uid"))
                    .filter(|u| !u.is_null())
                    .map(py_str)
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// `modifiers_str(p, iid)`: the tooltip attributes, "NAME,percent;…".
    pub fn modifiers_str(&self, p: &mut Profile, iid: &str, rng: &mut Random) -> String {
        let rec = self.state(p, iid, rng).unwrap_or(json!({}));
        rec["attribute"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a.get(1).and_then(num).unwrap_or(0.0) > 0.0)
            .map(|a| {
                format!(
                    "{},{}",
                    a.get(0)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_uppercase(),
                    1.max(py_round2(a.get(1).and_then(num).unwrap_or(0.0) * 100.0) as i64)
                )
            })
            .collect::<Vec<_>>()
            .join(";")
    }

    /// `mods(p, ship_loot, iids, level)`: the bonuses of the fitted modules (a valid ship, the first of each type).
    pub fn mods(
        &self,
        p: &mut Profile,
        ship_loot: &str,
        iids: &[i64],
        level: Option<i64>,
        rng: &mut Random,
    ) -> Map<String, Value> {
        let mut out = Map::new();
        let mut seen: HashSet<String> = HashSet::new();
        for iid in iids {
            let Some(loot) = p.d["items"].get(iid.to_string()).and_then(Value::as_str) else {
                continue;
            };
            let Some(info) = self.info(loot) else {
                continue;
            };
            let kind = info_type(info).unwrap_or("").to_string();
            if !seen.insert(kind) {
                continue;
            }
            if info.get("unstable").is_some() {
                let Some(rec) = self.state(p, &iid.to_string(), rng) else {
                    continue;
                };
                if !contains_str(rec.get("ships"), ship_loot) {
                    continue;
                }
                for a in rec["attribute"].as_array().into_iter().flatten() {
                    let attr = a.get(0).and_then(Value::as_str).unwrap_or("");
                    let v = a.get(1).and_then(num).unwrap_or(0.0);
                    for k in attr_keys(attr) {
                        add_effect(&mut out, k, &json!(v));
                    }
                }
            } else {
                if !contains_str(info.get("ships"), ship_loot) {
                    continue;
                }
                let mut eff = info["effects"].as_object().cloned().unwrap_or_default();
                if eff.contains_key("ep")
                    && loot.starts_with("equipment_shipupgrade_spc-xp")
                    && level.unwrap_or(0) >= XP_MAX_LEVEL
                {
                    eff.shift_remove("ep");
                }
                for (k, v) in eff {
                    add_effect(&mut out, &k, &v);
                }
            }
        }
        out
    }

    /// `equip_allowed(p, iid, ship_loot)`: a module fits only its own ships (the rolled ones when unstable).
    pub fn equip_allowed(
        &self,
        p: &mut Profile,
        iid: &str,
        ship_loot: &str,
        rng: &mut Random,
    ) -> bool {
        let Some(loot) = p.d["items"].get(iid).and_then(Value::as_str) else {
            return false;
        };
        let Some(info) = self.info(loot) else {
            return false;
        };
        if info.get("unstable").is_some() {
            self.state(p, iid, rng)
                .and_then(|r| r.get("ships").cloned())
                .is_some_and(|s| contains_str(Some(&s), ship_loot))
        } else {
            contains_str(info.get("ships"), ship_loot)
        }
    }

    /// `type_taken(p, iid, current)`: another module of this type is already fitted.
    pub fn type_taken(&self, p: &Profile, iid: i64, current: &[i64]) -> bool {
        let kind = p.d["items"]
            .get(iid.to_string())
            .and_then(Value::as_str)
            .and_then(|l| self.kind(l))
            .map(str::to_string);
        let Some(kind) = kind else {
            return false;
        };
        current.iter().any(|i| {
            *i != iid
                && p.d["items"]
                    .get(i.to_string())
                    .and_then(Value::as_str)
                    .and_then(|l| self.kind(l))
                    .is_some_and(|k| k == kind)
        })
    }
}

/// `(ITEMS.get(l) or {}).get('uid')` of the tooltip list; a missing or null id is skipped.
fn contains_str(list: Option<&Value>, wanted: &str) -> bool {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|s| s.as_str() == Some(wanted))
}

/// `out[k] = out.get(k, 0) + v`, keeping integers as integers like Python.
fn add_effect(out: &mut Map<String, Value>, k: &str, v: &Value) {
    let total = match (out.get(k).and_then(Value::as_i64), v.as_i64()) {
        (Some(a), Some(b)) => json!(a + b),
        _ => json!(out.get(k).and_then(num).unwrap_or(0.0) + v.as_f64().unwrap_or(0.0)),
    };
    out.insert(k.to_string(), total);
}

/// `p.resource(loot)` as the stored JSON value (an integer stays one).
fn resource_value(p: &Profile, loot: &str) -> Value {
    p.d.get("other_items")
        .and_then(|o| o.get(loot))
        .cloned()
        .unwrap_or(json!(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data")
            .canonicalize()
            .expect("data folder")
    }

    fn modules() -> ShipModules {
        ShipModules::load(&GameData::new(data_dir(), None)).expect("ship modules")
    }

    #[test]
    fn module_data() {
        let m = modules();
        assert!(m.unstable("equipment_shipupgrade_dmg-x1"));
        assert!(!m.unstable("equipment_shipupgrade_dmg-a01"));
        assert_eq!(m.slots("ship_goliath"), 3);
        assert!(m.ships.iter().any(|s| s == "ship_goliath"));
        assert!(!m.ships.iter().any(|s| s == "ship_admin"));
    }

    #[test]
    fn rolled_records_have_the_series_shape() {
        let m = modules();
        let mut rng = Random::new(1);
        let mut checked = 0;
        for (loot, info) in m.modules["modules"].as_object().into_iter().flatten() {
            if info.get("unstable").is_none() {
                continue;
            }
            let rec = m.roll(loot, &mut rng);
            let attrs = rec["attribute"].as_array().expect("attributes");
            assert!((1..=3).contains(&attrs.len()), "{loot}: {}", attrs.len());
            let ships = rec["ships"].as_array().expect("ships");
            assert!((1..=3).contains(&ships.len()), "{loot}: {}", ships.len());
            for a in attrs {
                let v = a[1].as_f64().unwrap();
                assert!(v > 0.0 && v < 1.0, "{loot}: {v}");
            }
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn roll_with_a_seed() {
        // The same seed and the same calls must draw what Python's random draws; the values themselves will be compared
        // against OpenOrbit by tools/ship_module_diff (the game seeds from the clock, so only the shape is fixed here).
        let m = modules();
        let mut rng = Random::new(42);
        let rec = m.roll("equipment_shipupgrade_dmg-x1", &mut rng);
        let n = rec["attribute"].as_array().map_or(0, Vec::len);
        assert!((1..=3).contains(&n));
        let s = rec["ships"].as_array().map_or(0, Vec::len);
        assert!((1..=3).contains(&s));
    }
}
