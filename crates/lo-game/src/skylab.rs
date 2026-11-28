//! Skylab (`skylab.py`), the module page: the current state, the next upgrade's price and the module's production or
//! storage rows. The action, robot and transport requests come next.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_core::settings::Settings;
use lo_save::Profile;
use serde_json::{Map, Value, json};

const ORE_ORDER: [&str; 8] = ["1", "2", "3", "11", "12", "4", "13", "14"];

pub struct Skylab {
    /// `skylab.json`.
    d: Value,
}

impl Skylab {
    pub fn load(data: &GameData) -> Result<Skylab, String> {
        let d = data
            .raw("skylab.json")
            .map_err(|e| format!("skylab.json: {e}"))?;
        Ok(Skylab { d })
    }

    fn ensure(&self, p: &mut Profile) {
        if p.d.get("skylab").is_some_and(|s| s.is_object()) {
            return;
        }
        let mut modules = Map::new();
        for (k, v) in self.d["start"]["modules"].as_object().into_iter().flatten() {
            modules.insert(
                k.clone(),
                json!({"level": v[0], "enabled": v[1], "upgrade": null}),
            );
        }
        p.d["skylab"] = json!({
            "modules": modules,
            "storage": self.d["start"]["storage"],
            "robots": {}, "backup": {}, "transport": null,
        });
        p.mark_dirty();
    }

    fn level(&self, p: &Profile, key: &str) -> i64 {
        p.d["skylab"]["modules"][key]
            .get("level")
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }

    fn row(&self, level: i64) -> Value {
        let rows = self.d["levels"].as_array().cloned().unwrap_or_default();
        if rows.is_empty() {
            return json!({});
        }
        let n = level.clamp(1, rows.len() as i64);
        rows[(n - 1) as usize].clone()
    }

    fn capacity(&self, settings: &Settings, ore: &str) -> i64 {
        let key = self.d["ores"][ore][1].as_str().unwrap_or("");
        let v = self.row(1)["storage"][key].as_f64().unwrap_or(0.0);
        let m = settings.multiplier("skylab_storage", None);
        if m == 1.0 { v as i64 } else { (v * m) as i64 }
    }

    fn production(&self, p: &Profile, settings: &Settings, key: &str) -> i64 {
        let lv = self.level(p, key);
        if lv <= 0 {
            return 0;
        }
        let k = settings.multiplier("skylab_production", None);
        let row = self.row(lv);
        if self.d["collectors"].get(key).is_some() {
            let raw = row["production"]["raw"].as_f64().unwrap_or(0.0);
            return (raw * self.efficiency(p, key) as f64 / 100.0 * k) as i64;
        }
        if let Some(refinery) = self.d["refineries"].get(key).and_then(Value::as_array) {
            let column = refinery.get(2).and_then(Value::as_str).unwrap_or("");
            return (row["production"][column].as_f64().unwrap_or(0.0) * k) as i64;
        }
        if key == "XENO_MODULE" {
            let column = self.d["xeno"]["column"].as_str().unwrap_or("");
            return (row["production"][column].as_f64().unwrap_or(0.0) * k) as i64;
        }
        0
    }

    fn bonus(&self, p: &Profile, key: &str) -> i64 {
        p.d["skylab"]["robots"]
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| self.d["robots"][r[0].as_i64()?.to_string()]["bonus"].as_i64())
            .sum()
    }

    fn efficiency(&self, p: &Profile, key: &str) -> i64 {
        100 + self.bonus(p, key)
    }

    fn ore_info(&self, settings: &Settings, ore: &str, n: i64, cap: Option<i64>) -> Value {
        let capacity = cap.unwrap_or_else(|| self.capacity(settings, ore));
        json!({"_": "SkylabStorageOreCommand", "current": n, "oreId": ore.parse::<i64>().unwrap_or(0),
               "capacity": capacity, "oreName": self.d["ores"][ore][0]})
    }

    fn robot_price(&self, settings: &Settings, kind: &str) -> (String, i64) {
        let p = &self.d["robots"][kind]["price"];
        let cur = p[0].as_str().unwrap_or("").to_string();
        let value = p[1].as_i64().unwrap_or(0);
        (cur, settings.price("service_price", value, Some("skylab")))
    }

    fn productivity(&self, settings: &Settings, p: &Profile, key: &str) -> Value {
        let price = |kind: &str| {
            let (cur, value) = self.robot_price(settings, kind);
            json!({"_": "SkylabRobotPriceCommand", "priceType": cur, "value": value})
        };
        json!({
            "_": "SkylabModuleProductivityCommand",
            "type1Price": price("1"),
            "efficienty": self.efficiency(p, key),
            "active": p.d["skylab"]["robots"].get(key).and_then(Value::as_array).map_or(0, Vec::len),
            "robotsLeftTimeList": [],
            "type2Price": price("2"),
            "bonus": self.bonus(p, key),
            "maxActive": self.d["robots"]["maximum"],
            "inStorage": p.d["skylab"]["backup"].get(key).and_then(Value::as_array).map_or(0, Vec::len),
        })
    }

    fn upgrade(&self, settings: &Settings, p: &Profile, key: &str) -> Value {
        let module = &self.d["modules"][key];
        let group = module["group"].as_str().unwrap_or("");
        let lv = self.level(p, key);
        let max = module["maximum"].as_i64().unwrap_or(0);
        let c = if group.is_empty() || lv >= max {
            None
        } else {
            self.d["costs"][group]
                .as_array()
                .and_then(|a| a.get(lv as usize))
                .cloned()
        };
        let price = |n: i64| settings.price("service_price", n, Some("skylab"));
        let (credits, uridium, source, seconds) = c
            .as_ref()
            .map(|c| {
                (
                    price(c["credits"].as_i64().unwrap_or(0)),
                    price(c["uridium"].as_i64().unwrap_or(0)),
                    c["source"].as_i64().unwrap_or(0),
                    settings.duration(c["duration_sec"].as_i64().unwrap_or(0), Some("skylab")),
                )
            })
            .unwrap_or((0, 0, 0, 0));
        json!({
            "_": "SkylabModuleUpgradeCommand",
            "timeLeft": 0,
            "credits": credits,
            "terbium": source,
            "uridiumInstant": uridium,
            "endurium": source,
            "prometium": source,
            "timeNormal": seconds / 60,
        })
    }

    /// `view`: `SkylabViewModuleBackCommand`.
    pub fn view(&self, key: &str, settings: &Settings, p: &mut Profile) -> Option<Msg> {
        self.d["modules"].get(key)?;
        self.ensure(p);
        let production = self.production(p, settings, key);
        let upgrade = self.upgrade(settings, p, key);
        let mut prod = Value::Null;
        let mut xeno = json!({"_": "SkylabXenoInfoCommand", "activeEfficiency": 0,
                              "activeConsumption": 0, "inactiveConsumption": 0, "activeEnergy": 0});
        let mut ores: Vec<Value> = Vec::new();
        if self.d["collectors"].get(key).is_some() {
            prod = self.productivity(settings, p, key);
            let ore = self.d["collectors"][key].as_str().unwrap_or("");
            ores.push(self.ore_info(settings, ore, production, None));
        } else if let Some(refinery) = self.d["refineries"].get(key).and_then(Value::as_array) {
            let out = refinery[0].as_str().unwrap_or("");
            let inputs = refinery[1].as_object().cloned().unwrap_or_default();
            for (ore, k) in inputs {
                ores.push(self.ore_info(
                    settings,
                    &ore,
                    -production * k.as_i64().unwrap_or(0),
                    None,
                ));
            }
            ores.push(self.ore_info(settings, out, production, None));
        } else if key == "XENO_MODULE" {
            let ore = self.d["xeno"]["ore"].as_str().unwrap_or("");
            xeno = json!({"_": "SkylabXenoInfoCommand", "activeEfficiency": production,
                          "activeConsumption": 0, "inactiveConsumption": 0,
                          "activeEnergy": 0});
            ores.push(self.ore_info(settings, ore, production, None));
        } else if key == "STORAGE_MODULE" {
            let lv = self.level(p, key);
            let max = self.d["modules"][key]["maximum"].as_i64().unwrap_or(0);
            let next = if lv < max {
                Some(self.row(lv + 1))
            } else {
                None
            };
            for ore in ORE_ORDER {
                let storage_key = self.d["ores"][ore][1].as_str().unwrap_or("");
                let (current, cap) = match &next {
                    Some(row) => {
                        let next_cap = row["storage"][storage_key].as_i64().unwrap_or(0);
                        (next_cap - self.capacity(settings, ore), Some(next_cap))
                    }
                    None => (0, None),
                };
                ores.push(self.ore_info(settings, ore, current, cap));
            }
        } else if key == "TRANSPORT_MODULE" {
            // no transport in progress
        }
        let efficiency = if self.d["collectors"].get(key).is_some() {
            self.efficiency(p, key)
        } else {
            0
        };
        Some((
            "SkylabViewModuleBackCommand".to_string(),
            json!({
                "collectorInfo": {"_": "SkylabCollectorInfoCommand", "production": production,
                                  "maxTime": 0, "leftTime": 0},
                "upgrade": upgrade,
                "productivity": prod,
                "xenoInfo": xeno,
                "strorageInfo": {"_": "SkylabStorageInfoCommand", "efficiency": efficiency,
                                 "infoOreList": ores},
                "moduleName": key,
            }),
        ))
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "SkylabViewModuleRequest" | "SkylabPurchaseRobotRequest"
        )
    }

    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        settings: &Settings,
        p: &mut Profile,
    ) -> Option<Vec<Msg>> {
        if name == "SkylabPurchaseRobotRequest" {
            let key = f.get("construction").and_then(Value::as_str).unwrap_or("");
            let kind = f.get("robotType").and_then(Value::as_i64).unwrap_or(1);
            if self.d["collectors"].get(key).is_none() || !(1..=2).contains(&kind) {
                // `buy_robot` answers nothing for a module that takes no robots
                return Some(Vec::new());
            }
            return None;
        }
        let key = f.get("moduleName").and_then(Value::as_str).unwrap_or("");
        self.view(key, settings, p).map(|m| vec![m])
    }
}
