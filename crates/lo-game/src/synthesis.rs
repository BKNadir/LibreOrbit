//! Synthesis (`synthesis.py`), first part: the recipe list (cannons, drives, the Star Up tab, the Assemblies and the
//! Resonator tab) and the empty inventory command; the item request only refuses an unknown recipe.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::resonator::Resonator;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

const INSTANCE: [&str; 3] = ["equipment_", "drone_", "pet_"];

/// A tab's table: its name and the recipes it lists.
type Table<'a> = (String, Vec<&'a Value>);
/// A tab: its group and its tables.
type Group<'a> = (String, Vec<Table<'a>>);

pub struct Synthesis {
    /// `particle.json`'s `synthesis` (recipes, buttons, ship ids).
    d: Value,
    /// `items_o6.json`'s `extra_recipes` (the Assemblies tab).
    extra: Value,
}

impl Synthesis {
    pub fn load(data: &GameData) -> Result<Synthesis, String> {
        let d = data
            .raw("particle.json")
            .map_err(|e| format!("particle.json: {e}"))?["synthesis"]
            .clone();
        let extra = data
            .raw("items_o6.json")
            .map_err(|e| format!("items_o6.json: {e}"))?["extra_recipes"]
            .clone();
        Ok(Synthesis { d, extra })
    }

    /// `module`: one Synthesis row.
    fn module(&self, r: &Value) -> Value {
        let mut costs: Vec<Value> = Vec::new();
        let star = r["input_star"].as_i64().unwrap_or(0);
        let amount = r["count"].as_i64().unwrap_or(0);
        for _ in 0..amount {
            costs.push(json!({
                "_": "SynthesisCostLootCommand",
                "lootId": r["input"],
                "amount": 1,
                "star": star,
                "certain": true,
            }));
        }
        for (k, v) in r["charge"].as_object().into_iter().flatten() {
            costs.push(json!({
                "_": "SynthesisCostLootCommand",
                "lootId": k,
                "amount": v,
                "star": 0,
                "certain": false,
            }));
        }
        let ship = r["ship"]
            .as_str()
            .and_then(|s| self.d["ship_ids"].get(s))
            .cloned()
            .unwrap_or(json!(0));
        json!({
            "_": "SynthesisModuleCommand",
            "star": r["star"],
            "moduleGroupType": format!("Synthesis_{}", r["table"].as_str().unwrap_or("")),
            "lootId": r["target"],
            "costs": costs,
            "affectedShip": ship,
        })
    }

    fn extra_module(&self, r: &Value) -> Value {
        let mut costs: Vec<Value> = Vec::new();
        for (loot, n) in r["inputs"].as_object().into_iter().flatten() {
            let n = n.as_i64().unwrap_or(0);
            if INSTANCE.iter().any(|p| loot.starts_with(p)) {
                for _ in 0..n {
                    costs.push(json!({
                        "_": "SynthesisCostLootCommand", "lootId": loot, "amount": 1,
                        "star": 0, "certain": true,
                    }));
                }
            } else {
                costs.push(json!({
                    "_": "SynthesisCostLootCommand", "lootId": loot, "amount": n,
                    "star": 0, "certain": false,
                }));
            }
        }
        json!({
            "_": "SynthesisModuleCommand",
            "star": r["star"],
            "moduleGroupType": self.extra["table"],
            "lootId": r["target"],
            "costs": costs,
            "affectedShip": 0,
        })
    }

    /// `list_cmd`: `SynthesisListCommand` (the tabs, their tables and the rows).
    pub fn list_cmd(&self, resonator: &Resonator) -> Msg {
        let mut groups: Vec<Group<'_>> = Vec::new();
        for r in self.d["recipes"].as_array().into_iter().flatten() {
            let group = r["group"].as_str().unwrap_or("").to_string();
            let table = r["table"].as_str().unwrap_or("").to_string();
            let gi = match groups.iter().position(|(g, _)| *g == group) {
                Some(i) => i,
                None => {
                    groups.push((group.clone(), Vec::new()));
                    groups.len() - 1
                }
            };
            let ti = match groups[gi].1.iter().position(|(t, _)| *t == table) {
                Some(i) => i,
                None => {
                    groups[gi].1.push((table.clone(), Vec::new()));
                    groups[gi].1.len() - 1
                }
            };
            groups[gi].1[ti].1.push(r);
        }
        let mut out: Vec<Value> = Vec::new();
        for (g, mut tables) in groups {
            tables.sort_by(|a, b| a.0.cmp(&b.0));
            let module_list: Vec<Value> = tables
                .into_iter()
                .map(|(t, rows)| {
                    json!({
                        "_": "SynthesisModuleListCommand",
                        "moduleListGroupType": format!("Synthesis_{t}"),
                        "modules": rows.iter().map(|r| self.module(r)).collect::<Vec<_>>(),
                    })
                })
                .collect();
            let button = if g == "star" {
                "synthesis_cannon_star_promote"
            } else {
                "Synthesis_button"
            };
            out.push(json!({
                "_": "SynthesisGroupCommand",
                "button": button,
                "group": self.d["buttons"].get(&g),
                "moduleList": module_list,
            }));
        }
        out.push(resonator.synthesis_group());
        let extra_modules: Vec<Value> = self.extra["recipes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| self.extra_module(r))
            .collect();
        out.push(json!({
            "_": "SynthesisGroupCommand",
            "button": "Synthesis_button",
            "group": self.extra["group"],
            "moduleList": [{
                "_": "SynthesisModuleListCommand",
                "moduleListGroupType": self.extra["table"],
                "modules": extra_modules,
            }],
        }));
        ("SynthesisListCommand".to_string(), json!({"groups": out}))
    }

    /// `inventory_cmds`: the window's item list (empty on a fresh save).
    pub fn inventory_cmds(&self) -> Vec<Msg> {
        vec![(
            "SynthesisInventoryCommand".to_string(),
            json!({"equipmentInventoryItems": [], "remove": false}),
        )]
    }

    /// `handle`: the list, and the refusal of an unknown recipe for the item request.
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        items: &ItemData,
        resonator: &Resonator,
        p: &mut Profile,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        let _ = p;
        if name == "SynthesisInventoryRequest" {
            let mut out = vec![self.list_cmd(resonator)];
            out.extend(self.inventory_cmds());
            return Some(out);
        }
        if name == "SynthesisItemRequest" {
            let id = f.get("synthesisId").and_then(Value::as_str).unwrap_or("");
            let parts: Vec<&str> = id.split('|').collect();
            let loot = parts.first().copied().unwrap_or("");
            let star: i64 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            let known =
                self.d["recipes"].as_array().into_iter().flatten().any(|r| {
                    r["target"].as_str() == Some(loot) && r["star"].as_i64() == Some(star)
                }) || self.extra["recipes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|r| {
                        r["target"].as_str() == Some(loot) && r["star"].as_i64() == Some(star)
                    });
            if !known {
                log(&format!("   Synthesis failed: no recipe ({id})"));
                let (n, m) = items.legacy("0|A|STM|Synthesis_error");
                let mut out = vec![(n.to_string(), m)];
                out.extend(self.inventory_cmds());
                return Some(out);
            }
            // The successful synthesis (items spent, rewards, new cannon) comes with particle.py.
        }
        None
    }
}

impl Resonator {
    /// `synthesis_group`: the Resonator tab (Intensify) of the Synthesis window.
    pub fn synthesis_group(&self) -> Value {
        let s = &self.d["synthesis"];
        let mut lists: Vec<Value> = Vec::new();
        for kind in self.d["kinds"].as_object().into_iter().flatten() {
            let table = s["tables"].get(kind.0);
            let mut levels: Vec<i64> = self.d["levels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| r["level"].as_i64())
                .filter(|l| *l > 1)
                .collect();
            levels.sort_unstable();
            let modules: Vec<Value> = levels
                .into_iter()
                .map(|lv| {
                    json!({
                        "_": "SynthesisModuleCommand",
                        "lootId": self.loot_of(kind.0, lv),
                        "star": 0,
                        "moduleGroupType": table,
                        "costs": [],
                        "affectedShip": 0,
                    })
                })
                .collect();
            lists.push(json!({
                "_": "SynthesisModuleListCommand",
                "moduleListGroupType": table,
                "modules": modules,
            }));
        }
        json!({
            "_": "SynthesisGroupCommand",
            "button": s["button"],
            "group": s["group"],
            "moduleList": lists,
        })
    }
}
