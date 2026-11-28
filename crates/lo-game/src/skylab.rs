//! Skylab (`skylab.py`), the module page: the current state, the next upgrade's price and the module's production or
//! storage rows. The action, robot and transport requests come next.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_core::settings::Settings;
use lo_save::Profile;
use serde_json::{Map, Value, json};

const ORE_ORDER: [&str; 8] = ["1", "2", "3", "11", "12", "4", "13", "14"];
/// `skylab.py`'s `ORDER`: the main page's modules.
const ORDER: [&str; 12] = [
    "DURANIUM_REFINERY",
    "BASE_MODULE",
    "ENDURIUM_COLLECTOR",
    "SOLAR_MODULE",
    "XENO_MODULE",
    "PROMETID_REFINERY",
    "STORAGE_MODULE",
    "TRANSPORT_MODULE",
    "SEPROM_REFINERY",
    "PROMETIUM_COLLECTOR",
    "TERBIUM_COLLECTOR",
    "PROMERIUM_REFINERY",
];
/// `REFINE_ORDER`: the refineries' production order (they share ores).
const REFINE_ORDER: [&str; 4] = [
    "PROMETID_REFINERY",
    "DURANIUM_REFINERY",
    "PROMERIUM_REFINERY",
    "SEPROM_REFINERY",
];

/// A working refinery in `produce`: its output ore, its hourly production, its inputs (`ore`, per unit) and the output's capacity.
type Refinery = (String, f64, Vec<(String, i64)>, i64);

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

    fn ensure(&self, p: &mut Profile, now: f64) {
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
        // `skylab.py` stores the amounts as floats: a save written by either side reads the same
        let mut storage = Map::new();
        for (k, v) in self.d["start"]["storage"].as_object().into_iter().flatten() {
            storage.insert(k.clone(), json!(v.as_f64().unwrap_or(0.0)));
        }
        p.d["skylab"] = json!({
            "modules": modules,
            "storage": storage,
            "robots": {}, "backup": {}, "transport": null, "last": now,
        });
        p.mark_dirty();
    }

    /// The state's creation at login (`game.py`: the world's tick reads it first, which sets `last`).
    pub fn open(&self, p: &mut Profile, now: f64) {
        self.ensure(p, now);
    }

    /// `Skylab.module`: the module's record, created at level 0 (`setdefault`).
    fn touch(&self, p: &mut Profile, key: &str) {
        let modules = p.d["skylab"]["modules"].as_object_mut().expect("skylab");
        modules
            .entry(key)
            .or_insert_with(|| json!({"level": 0, "enabled": false, "upgrade": null}));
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

    fn capacity(&self, settings: &Settings, p: &Profile, ore: &str) -> i64 {
        let key = self.d["ores"][ore][1].as_str().unwrap_or("");
        let v = self.row(self.level(p, "STORAGE_MODULE"))["storage"][key]
            .as_f64()
            .unwrap_or(0.0);
        let m = settings.multiplier("skylab_storage", None);
        if m == 1.0 {
            v as i64
        } else {
            ((v * m) as i64).min(i32::MAX as i64)
        }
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

    fn ore_info(
        &self,
        settings: &Settings,
        p: &Profile,
        ore: &str,
        n: i64,
        cap: Option<i64>,
    ) -> Value {
        let capacity = cap.unwrap_or_else(|| self.capacity(settings, p, ore));
        json!({"_": "SkylabStorageOreCommand", "current": n, "oreId": ore.parse::<i64>().unwrap_or(0),
               "capacity": capacity, "oreName": self.d["ores"][ore][0]})
    }

    fn robot_price(&self, settings: &Settings, kind: &str) -> (String, i64) {
        let p = &self.d["robots"][kind]["price"];
        let cur = p[0].as_str().unwrap_or("").to_string();
        let value = p[1].as_i64().unwrap_or(0);
        (cur, settings.price("service_price", value, Some("skylab")))
    }

    fn robots_left(&self, p: &Profile, key: &str, now: f64) -> Vec<Value> {
        p.d["skylab"]["robots"]
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let kind = r[0].as_i64()?;
                let end = r[1].as_f64()?;
                Some(json!({"_": "SkylabActiveRobotsLeftTimeCommand",
                             "uridium": if kind == 2 { 1 } else { 0 },
                             "leftTime": ((end - now) as i64).max(0)}))
            })
            .collect()
    }

    fn productivity(&self, settings: &Settings, p: &Profile, key: &str, now: f64) -> Value {
        let price = |kind: &str| {
            let (cur, value) = self.robot_price(settings, kind);
            json!({"_": "SkylabRobotPriceCommand", "priceType": cur, "value": value})
        };
        json!({
            "_": "SkylabModuleProductivityCommand",
            "type1Price": price("1"),
            "efficienty": self.efficiency(p, key),
            "active": p.d["skylab"]["robots"].get(key).and_then(Value::as_array).map_or(0, Vec::len),
            "robotsLeftTimeList": self.robots_left(p, key, now),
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

    /// `transport_time`: `unit_sec` per ore (everyone is Premium: `premium_unit_sec`, `player_profile.py`).
    fn transport_time(&self, settings: &Settings, total: f64) -> i64 {
        let per = self.d["transport"]["premium_unit_sec"]
            .as_f64()
            .unwrap_or(0.0);
        settings.duration((total * per).ceil() as i64, Some("skylab"))
    }

    /// `view`: `SkylabViewModuleBackCommand`.
    pub fn view(&self, key: &str, settings: &Settings, p: &mut Profile, now: f64) -> Option<Msg> {
        self.d["modules"].get(key)?;
        self.ensure(p, now);
        self.touch(p, key);
        let production = self.production(p, settings, key);
        let upgrade = self.upgrade(settings, p, key);
        let mut info = json!({"_": "SkylabCollectorInfoCommand", "production": production,
                              "maxTime": 0, "leftTime": 0});
        let mut prod = Value::Null;
        let mut xeno = json!({"_": "SkylabXenoInfoCommand", "activeEfficiency": 0,
                              "activeConsumption": 0, "inactiveConsumption": 0, "activeEnergy": 0});
        let mut ores: Vec<Value> = Vec::new();
        if self.d["collectors"].get(key).is_some() {
            prod = self.productivity(settings, p, key, now);
            let ore = self.d["collectors"][key].as_str().unwrap_or("");
            ores.push(self.ore_info(settings, p, ore, production, None));
        } else if let Some(refinery) = self.d["refineries"].get(key).and_then(Value::as_array) {
            let out = refinery[0].as_str().unwrap_or("");
            let inputs = refinery[1].as_object().cloned().unwrap_or_default();
            for (ore, k) in inputs {
                ores.push(self.ore_info(
                    settings,
                    p,
                    &ore,
                    -production * k.as_i64().unwrap_or(0),
                    None,
                ));
            }
            ores.push(self.ore_info(settings, p, out, production, None));
        } else if key == "XENO_MODULE" {
            let ore = self.d["xeno"]["ore"].as_str().unwrap_or("");
            // the refine of the Xenomit from the storage (`skylab.py`: `activeConsumption`)
            let consumo = if self.working(p, "PROMERIUM_REFINERY") {
                let k = self.d["refineries"]["PROMERIUM_REFINERY"][1]
                    .get(ore)
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                self.production(p, settings, "PROMERIUM_REFINERY") * k
            } else {
                0
            };
            xeno = json!({"_": "SkylabXenoInfoCommand", "activeEfficiency": production,
                          "activeConsumption": consumo, "inactiveConsumption": 0,
                          "activeEnergy": self.energy(p, key)});
            ores.push(self.ore_info(settings, p, ore, production, None));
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
                        (next_cap - self.capacity(settings, p, ore), Some(next_cap))
                    }
                    None => (0, None),
                };
                ores.push(self.ore_info(settings, p, ore, current, cap));
            }
        } else if key == "TRANSPORT_MODULE" {
            // a transport in progress: its load and the times (`skylab.py`)
            if let Some(tr) = p.d["skylab"].get("transport").filter(|t| !t.is_null()) {
                let cargo = tr
                    .get("cargo")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let total: f64 = cargo.values().filter_map(Value::as_f64).sum();
                let end = tr.get("end_time").and_then(Value::as_f64).unwrap_or(0.0);
                info = json!({"_": "SkylabCollectorInfoCommand", "production": total as i64,
                              "maxTime": self.transport_time(settings, total),
                              "leftTime": ((end - now) as i64).max(0)});
                let mut rows: Vec<(&String, &Value)> = cargo.iter().collect();
                rows.sort_by_key(|(o, _)| {
                    ORE_ORDER.iter().position(|x| x == *o).unwrap_or(usize::MAX)
                });
                for (ore, n) in rows {
                    let n = n.as_f64().unwrap_or(0.0) as i64;
                    ores.push(self.ore_info(settings, p, ore, n, None));
                }
            }
        }
        let efficiency = if self.d["collectors"].get(key).is_some() {
            self.efficiency(p, key)
        } else {
            0
        };
        Some((
            "SkylabViewModuleBackCommand".to_string(),
            json!({
                "collectorInfo": info,
                "upgrade": upgrade,
                "productivity": prod,
                "xenoInfo": xeno,
                "strorageInfo": {"_": "SkylabStorageInfoCommand", "efficiency": efficiency,
                                 "infoOreList": ores},
                "moduleName": key,
            }),
        ))
    }

    fn amount(&self, p: &Profile, ore: &str) -> i64 {
        p.d["skylab"]["storage"]
            .get(ore)
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64
    }

    fn energy(&self, p: &Profile, key: &str) -> i64 {
        if key == "SOLAR_MODULE" {
            return 0;
        }
        let lv = self.level(p, key);
        if lv <= 0 {
            return 0;
        }
        self.row(lv)["energy"].as_i64().unwrap_or(0)
    }

    fn working(&self, p: &Profile, key: &str) -> bool {
        let module = &p.d["skylab"]["modules"][key];
        let upgrade = module.get("upgrade").is_some_and(|u| !u.is_null());
        !upgrade
            && module
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            && self.level(p, key) > 0
    }

    fn state(&self, p: &Profile, key: &str) -> &'static str {
        if p.d["skylab"]["modules"][key]
            .get("upgrade")
            .is_some_and(|u| !u.is_null())
        {
            return "UPGRADE";
        }
        if self.working(p, key) {
            "ACTIVE"
        } else {
            "INACTIVE"
        }
    }

    fn consumption(&self, p: &Profile, keys: &[String]) -> i64 {
        keys.iter()
            .filter(|k| k.as_str() != "SOLAR_MODULE" && self.working(p, k))
            .map(|k| self.energy(p, k))
            .sum()
    }

    fn solar(&self, p: &Profile) -> i64 {
        self.row(self.level(p, "SOLAR_MODULE"))["solar"]
            .as_i64()
            .unwrap_or(0)
    }

    /// `produce`: the collectors, the Xeno module and the refineries fill the storage (`hours` of production).
    fn produce(&self, settings: &Settings, p: &mut Profile, hours: f64) {
        let collectors: Vec<(String, f64, i64)> = self.d["collectors"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| self.working(p, k))
            .map(|(k, ore)| {
                let ore = ore.as_str().unwrap_or("").to_string();
                (
                    ore.clone(),
                    self.production(p, settings, k) as f64,
                    self.capacity(settings, p, &ore),
                )
            })
            .collect();
        let xeno = self.working(p, "XENO_MODULE").then(|| {
            let ore = self.d["xeno"]["ore"].as_str().unwrap_or("").to_string();
            (
                ore.clone(),
                self.production(p, settings, "XENO_MODULE") as f64,
                self.capacity(settings, p, &ore),
            )
        });
        let refineries: Vec<Refinery> = REFINE_ORDER
            .iter()
            .filter(|k| self.working(p, k))
            .filter_map(|k| {
                let r = self.d["refineries"].get(*k)?;
                let out = r[0].as_str()?.to_string();
                let inputs: Vec<(String, i64)> = r[1]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(o, k)| (o.clone(), k.as_i64().unwrap_or(0)))
                    .collect();
                Some((
                    out.clone(),
                    self.production(p, settings, k) as f64,
                    inputs,
                    self.capacity(settings, p, &out),
                ))
            })
            .collect();
        let st = p.d["skylab"]["storage"].as_object_mut().expect("skylab");
        let get =
            |st: &Map<String, Value>, ore: &str| st.get(ore).and_then(Value::as_f64).unwrap_or(0.0);
        for (ore, prod, cap) in collectors {
            add_ore(st, &ore, prod * hours, cap);
        }
        if let Some((ore, prod, cap)) = xeno {
            add_ore(st, &ore, prod * hours, cap);
        }
        for (out, prod, inputs, cap) in refineries {
            let mut n = prod * hours;
            n = n.min(cap as f64 - get(st, &out));
            for (o, k) in &inputs {
                n = n.min(get(st, o) / *k as f64);
            }
            if n <= 0.0 {
                continue;
            }
            for (o, k) in &inputs {
                let cur = get(st, o);
                st.insert(o.clone(), json!((cur - n * *k as f64).max(0.0)));
            }
            add_ore(st, &out, n, cap);
        }
        p.mark_dirty();
    }

    /// `advance`: the production since the last computation, then the events in between (an upgrade, a robot, a transport).
    /// Nothing runs on a fresh profile yet, so the loop is one step up to now.
    fn advance(&self, settings: &Settings, p: &mut Profile, now: f64) {
        let last = p.d["skylab"]
            .get("last")
            .and_then(Value::as_f64)
            .unwrap_or(now);
        let t = last.min(now);
        if now > t {
            self.produce(settings, p, (now - t) / 3600.0);
        }
        p.d["skylab"]["last"] = json!(now);
        p.mark_dirty();
    }

    /// `main_view`: `SkylabMainViewCommand` (the modules and the storage).
    fn main_view(&self, settings: &Settings, p: &mut Profile, now: f64) -> Msg {
        self.ensure(p, now);
        for key in ORDER {
            self.touch(p, key);
        }
        let keys: Vec<String> = self.d["modules"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect();
        let mut ordered: Vec<String> = Vec::new();
        for k in ORDER {
            if keys.iter().any(|x| x == k) {
                ordered.push(k.to_string());
            }
        }
        let consumption = self.consumption(p, &keys);
        let solar = self.solar(p);
        let mods: Vec<Value> = ordered
            .iter()
            .map(|key| {
                let power = if key == "SOLAR_MODULE" {
                    consumption
                } else if self.working(p, key) {
                    self.energy(p, key)
                } else {
                    0
                };
                let max_power = if key == "SOLAR_MODULE" { solar } else { -1 };
                json!({
                    "_": "SkylabMainViewModuleCommand",
                    "maxLevel": self.d["modules"][key]["maximum"],
                    "state": self.state(p, key),
                    "moduleType": key,
                    "efficiency": if self.d["collectors"].get(key).is_some() {
                        self.bonus(p, key)
                    } else {
                        0
                    },
                    "currentPower": power,
                    "maxPower": max_power,
                    "level": self.level(p, key),
                })
            })
            .collect();
        let ores: Vec<Value> = ORE_ORDER
            .iter()
            .map(|ore| {
                json!({
                    "_": "SkylabStorageOreCommand",
                    "current": self.amount(p, ore),
                    "oreId": ore.parse::<i64>().unwrap_or(0),
                    "capacity": self.capacity(settings, p, ore),
                    "oreName": self.d["ores"][*ore][0],
                })
            })
            .collect();
        (
            "SkylabMainViewCommand".to_string(),
            json!({"listModule": mods, "oreList": ores}),
        )
    }

    /// `receipt`: the action's pop-up (`SkylabUnifiedReceiptCommand`).
    fn receipt(&self, p: &Profile, construction: &str, subaction: &str, now: f64) -> Msg {
        let robots = if self.d["collectors"].get(construction).is_some() {
            self.robots_left(p, construction, now)
        } else {
            Vec::new()
        };
        (
            "SkylabUnifiedReceiptCommand".to_string(),
            json!({
                "construction": "",
                "resultId": 0,
                "transportPrice": self.d["transport"]["fast_uridium"],
                "robotsLeftTimeList": robots,
                "subaction": subaction,
                "errorId": [],
                "sucessId": [],
            }),
        )
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "SkylabViewModuleRequest" | "SkylabPurchaseRobotRequest" | "SkylabActionRequest"
        )
    }

    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        settings: &Settings,
        p: &mut Profile,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        self.ensure(p, now);
        self.advance(settings, p, now);
        if name == "SkylabActionRequest" {
            let sub = f.get("subaction").and_then(Value::as_str).unwrap_or("");
            let known = [
                "",
                "upgrade",
                "instantUpgrade",
                "instantFinishUpgrade",
                "abortUpgrade",
                "setActive",
                "setInactive",
                "startTransport",
            ];
            if !known.contains(&sub) {
                log(&format!("   Skylab: unknown operation '{sub}'"));
            } else if !sub.is_empty() {
                return None;
            }
            let construction = f.get("construction").and_then(Value::as_str).unwrap_or("");
            return Some(vec![
                self.main_view(settings, p, now),
                self.receipt(p, construction, sub, now),
            ]);
        }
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
        Some(self.view(key, settings, p, now).into_iter().collect())
    }
}

/// `produce`'s `add`: the ore fills the storage up to its capacity.
fn add_ore(st: &mut Map<String, Value>, ore: &str, n: f64, cap: i64) {
    if n <= 0.0 {
        return;
    }
    let cur = st.get(ore).and_then(Value::as_f64).unwrap_or(0.0);
    st.insert(ore.to_string(), json!((cur + n).min(cap as f64)));
}
