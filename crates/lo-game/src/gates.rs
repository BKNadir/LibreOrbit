//! Galaxy Gates (OpenOrbit's `galaxy_gates.py`). Ported so far: the profile's gate records (`d`, `fresh`), the
//! builder's window (`info_cmd`, from the recorded template with the profile's gate values and the period's timed
//! bonuses), the parts of a gate, the saved spin amount and buying a life. Spins, preparing a gate and the gate maps
//! come next.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

static EMPTY: Vec<Value> = Vec::new();

pub const ERR_NONE: i64 = 0;
pub const ERR_OTHER: i64 = 2;

pub struct Gates {
    /// `gates.json`: the gates and the builder's spin amounts.
    pub d: Value,
    /// gate uid -> gate key (`BY_ID`).
    pub by_id: Map<String, Value>,
}

impl Gates {
    pub fn load(data: &GameData) -> Result<Gates, String> {
        let d = data
            .raw("gates.json")
            .map_err(|e| format!("gates.json: {e}"))?;
        let by_id = d["gates"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((v["uid"].as_i64()?.to_string(), json!(k))))
            .collect();
        Ok(Gates { d, by_id })
    }

    /// `fresh`: a gate's record in the profile.
    fn fresh(&self, key: &str, old: Option<&Value>) -> Value {
        let g = &self.d["gates"][key];
        let next: Vec<Value> = old
            .and_then(|o| o.get("next"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out = json!({
            "parts": next, "ready": false, "wave": 0,
            "hp": g["hp"].as_i64().unwrap_or(0), "lives_bought": 0,
            "done": old.and_then(|o| o.get("done")).cloned().unwrap_or(json!(0)),
        });
        if g.get("sources").is_some() {
            out["source"] = json!({});
        }
        out
    }

    /// `Gates.d`: the profile's gate section with every gate's record.
    pub fn ensure(&self, p: &mut Profile) {
        if !p.d["gates"].is_object() {
            p.d["gates"] = json!({"energy": 0, "multiplier": 0, "spin": 1,
                                  "log_disk": 0, "voucher": 0, "gates": {}});
        }
        if !p.d["gates"]["gates"].is_object() {
            p.d["gates"]["gates"] = json!({});
        }
        let keys: Vec<String> = self.d["gates"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            let have = p.d["gates"]["gates"].get(&key).is_some();
            if !have {
                let rec = self.fresh(&key, None);
                p.d["gates"]["gates"][&key] = rec;
                p.mark_dirty();
            } else if self.d["gates"][&key].get("sources").is_some()
                && !p.d["gates"]["gates"][&key]["source"].is_object()
            {
                p.d["gates"]["gates"][&key]["source"] = json!({});
            }
        }
    }

    /// `part_ids`: the collected parts, sorted.
    fn part_ids(p: &Profile, key: Option<&str>) -> Vec<Value> {
        let Some(key) = key else {
            return Vec::new();
        };
        let mut parts: Vec<Value> = p.d["gates"]["gates"][key]["parts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        parts.sort_by(|a, b| match (a.as_i64(), b.as_i64()) {
            (Some(x), Some(y)) => x.cmp(&y),
            _ => a.to_string().cmp(&b.to_string()),
        });
        parts
    }

    /// `parts_cmd`: `GalaxyGateBuilderGetGatePartsRequest`.
    pub fn parts_cmd(&self, p: &Profile, f: &Value) -> Msg {
        let gid = f.get("gateId").and_then(Value::as_i64).unwrap_or(0);
        let key = self
            .by_id
            .get(&gid.to_string())
            .and_then(Value::as_str)
            .map(str::to_string);
        (
            "GalaxyGateBuilderGetGatePartsCommand".to_string(),
            json!({
                "gateId": gid,
                "gatePartIds": Self::part_ids(p, key.as_deref()),
                "errorCode": if key.is_some() { ERR_NONE } else { ERR_OTHER },
            }),
        )
    }

    /// `life_price`: the next life's price (-1 while the gate is not ready).
    fn life_price(&self, p: &Profile, key: &str) -> i64 {
        let g = &p.d["gates"]["gates"][key];
        if !g["ready"].as_bool().unwrap_or(false) {
            return -1;
        }
        let pr = self.d["life_prices"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let n = g["lives_bought"].as_i64().unwrap_or(0) as usize;
        pr.get(n.min(pr.len().saturating_sub(1)))
            .and_then(Value::as_i64)
            .unwrap_or(-1)
    }

    /// `buy_life`: `GalaxyGateBuilderBuyLifeRequest`.
    pub fn buy_life(&self, p: &Profile, f: &Value) -> Msg {
        let gid = f.get("gateId").and_then(Value::as_i64).unwrap_or(0);
        let key = self
            .by_id
            .get(&gid.to_string())
            .and_then(Value::as_str)
            .map(str::to_string);
        let price = key.as_deref().map_or(-1, |k| self.life_price(p, k));
        let err = if price < 0 {
            ERR_OTHER
        } else {
            let money = p.d["pilot"]
                .get("uridium")
                .and_then(lo_save::hangar::num)
                .unwrap_or(0.0) as i64;
            if money < price { 1 } else { ERR_NONE }
        };
        let g = key
            .as_deref()
            .map_or(json!(-1), |k| p.d["gates"]["gates"][k]["hp"].clone());
        let mult = key.as_deref().map_or(0, |k| {
            if ["alpha", "beta", "gamma"].contains(&k) {
                p.d["gates"]["multiplier"].as_i64().unwrap_or(0)
            } else {
                p.d["gates"]["gates"][k]
                    .get("multiplier")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
            }
        });
        (
            "GalaxyGateBuilderBuyLifeCommand".to_string(),
            json!({
                "samples": p.d["gates"]["energy"].as_i64().unwrap_or(0),
                "multiplier": mult, "gateId": gid, "errorCode": err,
                "lifePrice": price,
                "money": p.d["pilot"].get("uridium").cloned().unwrap_or(json!(0)),
                "gateMode": key.unwrap_or_default(), "livesLeft": g,
            }),
        )
    }

    /// The gate's collected parts; while a built gate is on the map the new parts go to `next` (`Gates.parts`).
    fn parts_for<'a>(&self, p: &'a Profile, key: &str) -> &'a Vec<Value> {
        let g = &p.d["gates"]["gates"][key];
        let field = if g["ready"].as_bool().unwrap_or(false) {
            "next"
        } else {
            "parts"
        };
        g[field].as_array().unwrap_or(&EMPTY)
    }

    fn built(&self, p: &Profile, key: &str) -> bool {
        self.parts_for(p, key).len() >= self.d["gates"][key]["part"].as_i64().unwrap_or(0) as usize
    }

    /// `state`: 0 in progress, 1 finished (built and not prepared).
    fn state(&self, p: &Profile, key: &str) -> i64 {
        let ready = p.d["gates"]["gates"][key]["ready"]
            .as_bool()
            .unwrap_or(false);
        i64::from(self.built(p, key) && !ready)
    }

    fn mult(&self, p: &Profile, key: &str) -> i64 {
        if ["alpha", "beta", "gamma"].contains(&key) {
            p.d["gates"]["multiplier"].as_i64().unwrap_or(0)
        } else {
            p.d["gates"]["gates"][key]
                .get("multiplier")
                .and_then(Value::as_i64)
                .unwrap_or(0)
        }
    }

    /// `sub_waves`: the client's wave counter after `n` main waves.
    fn sub_waves(&self, key: &str, n: i64) -> i64 {
        let waves = self.d["gates"][key]["waves"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        waves
            .iter()
            .take(n.max(0) as usize)
            .map(|w| {
                let sum: i64 = w
                    .get("group_counter")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_i64).sum())
                    .unwrap_or_else(|| w["groups"].as_array().map_or(0, |a| a.len() as i64));
                sum + i64::from(w["alien_spawns"].as_array().into_iter().flatten().any(|a| {
                    a.get("permanent")
                        .is_some_and(|v| v.as_bool().unwrap_or(false))
                }))
            })
            .sum()
    }

    /// The window's percentages (`percentages`: total 100, largest remainder).
    fn percentages(&self, settings: &lo_core::settings::Settings) -> Map<String, Value> {
        let f = settings.multiplier("gate_part", None);
        let raw: Vec<(i64, f64)> = self.d["probability"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let c = r[0].as_i64()?;
                let w = r[1].as_f64()? * if c == 4 { f } else { 1.0 };
                Some((c, w))
            })
            .collect();
        let tot: f64 = raw.iter().map(|(_, w)| w).sum();
        let tot = if tot == 0.0 { 1.0 } else { tot };
        let parts: Vec<(i64, f64)> = raw.iter().map(|(c, w)| (*c, 100.0 * w / tot)).collect();
        let mut out: Map<String, Value> = parts
            .iter()
            .map(|(c, v)| (c.to_string(), json!(*v as i64)))
            .collect();
        let given: i64 = out.values().filter_map(Value::as_i64).sum();
        let mut rest: Vec<(i64, f64)> = parts.iter().map(|(c, v)| (*c, v - v.floor())).collect();
        rest.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (c, _) in rest.into_iter().take((100 - given).max(0) as usize) {
            let n = out.get(&c.to_string()).and_then(Value::as_i64).unwrap_or(0) + 1;
            out.insert(c.to_string(), json!(n));
        }
        out
    }

    /// `bonus_period`: (index, end) of the timed bonuses, aligned to local midnight.
    fn bonus_period(settings: &lo_core::settings::Settings, now: f64) -> (i64, f64) {
        let hours = settings
            .get("gate_bonus_hours")
            .as_i64()
            .unwrap_or(24)
            .max(1);
        let span = (hours * 3600) as f64;
        let off = lo_core::pytime::utc_offset(now) as f64;
        let idx = ((now + off) / span).floor() as i64;
        (idx, (idx + 1) as f64 * span - off)
    }

    /// `bonus_selection`: this period's bonus gates -> {gate: (loot, count)}.
    fn bonus_selection(
        &self,
        settings: &lo_core::settings::Settings,
        now: f64,
    ) -> Map<String, Value> {
        let n = settings.get("gate_bonus_count").as_i64().unwrap_or(0);
        let gates: Vec<String> = self.d["bonus"]["gates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|g| self.d["gates"].get(*g).is_some())
            .map(str::to_string)
            .collect();
        let pool: Vec<Value> = self.d["bonus"]["rewards"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if n <= 0 || gates.is_empty() || pool.is_empty() {
            return Map::new();
        }
        let (idx, _) = Self::bonus_period(settings, now);
        let hours = settings
            .get("gate_bonus_hours")
            .as_i64()
            .unwrap_or(24)
            .max(1);
        let mut rng =
            lo_core::pyrandom::Random::from_str_seed(&format!("kapi-bonus-{hours}-{idx}"));
        let pick = rng.sample(&gates, (n as usize).min(gates.len()));
        let loots = if pool.len() >= pick.len() {
            rng.sample(&pool, pick.len())
        } else {
            pick.iter()
                .map(|_| rng.choice(&pool).clone())
                .collect::<Vec<_>>()
        };
        let mult = settings.multiplier("gate_bonus_multiplier", None);
        let mut pick_iter = pick.into_iter();
        let mut out = Map::new();
        for row in loots {
            let Some(g) = pick_iter.next() else { break };
            let n = row[1]
                .as_i64()
                .or_else(|| {
                    row[1].as_array().map(|r| {
                        rng.randint(
                            r.first().and_then(Value::as_i64).unwrap_or(0),
                            r.get(1).and_then(Value::as_i64).unwrap_or(0),
                        )
                    })
                })
                .unwrap_or(1);
            let count = if n <= 1 || mult == 1.0 {
                n
            } else {
                1.max(crate::upgrades::round_half_even(n as f64 * mult))
            };
            out.insert(g, json!([row[0].as_str().unwrap_or("").to_string(), count]));
        }
        out
    }

    /// `bonus_modules`: the gate's timed bonus (or []).
    fn bonus_modules(
        &self,
        p: &Profile,
        key: &str,
        settings: &lo_core::settings::Settings,
        now: f64,
    ) -> Value {
        let sel = self.bonus_selection(settings, now);
        let Some(row) = sel.get(key) else {
            return json!([]);
        };
        let taken =
            p.d.get("gates")
                .and_then(|g| g.get("bonus"))
                .and_then(|b| b.get("claimed"))
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(key)));
        let (_, end) = Self::bonus_period(settings, now);
        json!([{
            "_": "GalaxyGateBuilderBonusGGRewardModule",
            "claimed": taken,
            "countdown": (end - now).max(0.0) as i64,
            "lootId": row[0],
            "amount": row[1],
        }])
    }

    /// The energy price and whether the gate weekend is on (`energy_price`).
    fn energy_price(
        &self,
        settings: &lo_core::settings::Settings,
        cal: &crate::event_calendar::EventCalendar,
        discount: f64,
        now: f64,
    ) -> (i64, bool) {
        let sale = cal.is_active("gate_weekend", now);
        let weekend = if sale {
            self.d["weekend_discount"].as_f64().unwrap_or(0.0)
        } else {
            0.0
        };
        let base = self.d["energy_price"].as_f64().unwrap_or(0.0);
        let f = (1.0 - discount - weekend) * settings.multiplier("gate_price", None);
        (crate::upgrades::round_half_even(base * f), sale)
    }

    /// `gate_module`: a template gate with the profile's values.
    #[allow(clippy::too_many_arguments)]
    fn gate_module(
        &self,
        tpl: &Value,
        key: &str,
        p: &Profile,
        settings: &lo_core::settings::Settings,
        now: f64,
    ) -> Value {
        let g = &self.d["gates"][key];
        let mut out = tpl.as_object().cloned().unwrap_or_default();
        if out
            .get("probabilityModules")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
            && settings.multiplier("gate_part", None) != 1.0
        {
            let pct = self.percentages(settings);
            let mods: Vec<Value> = out["probabilityModules"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| {
                    let mut m = m.as_object().cloned().unwrap_or_default();
                    let cat = m.get("category").and_then(Value::as_i64).unwrap_or(0);
                    let v = pct
                        .get(&cat.to_string())
                        .cloned()
                        .unwrap_or_else(|| m.get("percentage").cloned().unwrap_or(json!(0)));
                    m.insert("percentage".into(), v);
                    Value::Object(m)
                })
                .collect();
            out.insert("probabilityModules".into(), Value::Array(mods));
        }
        let prof = &p.d["gates"]["gates"][key];
        let wave = prof["wave"].as_i64().unwrap_or(0);
        let ready = prof["ready"].as_bool().unwrap_or(false);
        out.insert("currPart".into(), json!(self.parts_for(p, key).len()));
        out.insert("currWave".into(), json!(self.sub_waves(key, wave)));
        out.insert("state".into(), json!(self.state(p, key)));
        out.insert(
            "livesLeft".into(),
            if ready { prof["hp"].clone() } else { json!(-1) },
        );
        out.insert(
            "lifePrice".into(),
            json!(if ready {
                let pr = self.d["life_prices"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let n = prof["lives_bought"].as_i64().unwrap_or(0) as usize;
                let raw = pr
                    .get(n.min(pr.len().saturating_sub(1)))
                    .and_then(Value::as_i64)
                    .unwrap_or(-1);
                if raw < 0 {
                    -1
                } else {
                    crate::upgrades::round_half_even(
                        raw as f64 * settings.multiplier("gate_price", None),
                    )
                }
            } else {
                -1
            }),
        );
        out.insert("multiplier".into(), json!(self.mult(p, key)));
        out.insert("mode".into(), json!(key));
        out.insert("id".into(), g["uid"].clone());
        out.insert(
            "bonusGGRewardModules".into(),
            self.bonus_modules(p, key, settings, now),
        );
        if g.get("sources").is_some() {
            let source = prof.get("source").and_then(Value::as_object);
            let rows: Vec<Value> = g["sources"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, n)| {
                    json!({
                        "_": "GalaxyGateBuilderMultiGateProgressModule",
                        "total": n,
                        "current": source.and_then(|s| s.get(k)).and_then(Value::as_i64).unwrap_or(0),
                        "name": self.d["gates"][k]["name"].as_str().unwrap_or(k).replace(" Gate", ""),
                    })
                })
                .collect();
            out.insert("multiGateProgressModules".into(), Value::Array(rows));
            out.insert("probabilityModules".into(), json!([]));
        }
        Value::Object(out)
    }

    /// `seen`: the compared section of the info command (`Gates.seen`), without the bonus countdowns.
    pub fn seen(cmd: &Value) -> String {
        let mut gates = cmd["gates"].clone();
        for g in gates.as_array_mut().into_iter().flatten() {
            if let Some(list) = g
                .get_mut("bonusGGRewardModules")
                .and_then(Value::as_array_mut)
            {
                for m in list {
                    if let Some(o) = m.as_object_mut() {
                        o.shift_remove("countdown");
                    }
                }
            }
        }
        lo_core::pyjson::dumps_compact(&json!([gates, cmd["samples"]]))
    }

    /// `info_cmd`: `GalaxyGateBuilderInfoCommand` from the recorded template, values from the profile.
    #[allow(clippy::too_many_arguments)]
    pub fn info_cmd(
        &self,
        tpl: &Value,
        p: &Profile,
        settings: &lo_core::settings::Settings,
        cal: &crate::event_calendar::EventCalendar,
        discount: f64,
        now: f64,
    ) -> Msg {
        let mut t = tpl.clone();
        if let Some(o) = t.as_object_mut() {
            o.shift_remove("_m");
        }
        let (price, sale) = self.energy_price(settings, cal, discount, now);
        let mut gates: Vec<Value> = Vec::new();
        let mut have: std::collections::HashSet<String> = std::collections::HashSet::new();
        for m in t["gates"].as_array().into_iter().flatten() {
            let key = m
                .get("id")
                .and_then(Value::as_i64)
                .and_then(|id| self.by_id.get(&id.to_string()))
                .and_then(Value::as_str)
                .map(str::to_string);
            match key {
                Some(key) => {
                    gates.push(self.gate_module(m, &key, p, settings, now));
                    have.insert(key);
                }
                None => gates.push(m.clone()),
            }
        }
        let keys: Vec<String> = self.d["gates"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            if have.contains(&key) {
                continue;
            }
            let tpl = json!({
                "_": "GalaxyGateBuilderGateModule",
                "bonusGGRewardModules": [], "currWave": 0, "mode": key, "currPart": 0,
                "boosts": [], "state": 0, "probabilityModules": [], "lifePrice": -1, "id": 0,
                "multiplier": 0, "multiGateProgressModules": [], "livesLeft": -1,
            });
            gates.push(self.gate_module(&tpl, &key, p, settings, now));
        }
        let money = p.d["pilot"].get("uridium").cloned().unwrap_or(json!(0));
        let spin = p.d["gates"]["spin"].clone();
        if let Some(o) = t.as_object_mut() {
            o.insert("gates".into(), Value::Array(gates));
            o.insert("samples".into(), p.d["gates"]["energy"].clone());
            o.insert("money".into(), money);
            o.insert("energy_cost".into(), json!(price));
            o.insert("spinOnSale".into(), json!(sale));
            o.insert("spinamount_selected".into(), spin);
            o.insert("spinAmounts".into(), self.d["spin_amounts"].clone());
            o.insert(
                "galaxyGateDay".into(),
                json!(cal.is_active("gg_double_reward", now)),
            );
        }
        ("GalaxyGateBuilderInfoCommand".to_string(), t)
    }

    /// `save_spin`: the spin amount chosen in the builder (no reply).
    pub fn save_spin(&self, p: &mut Profile, f: &Value) {
        let n = f.get("spinAmount").cloned().unwrap_or(Value::Null);
        let allowed = self.d["spin_amounts"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| *v == n);
        if allowed {
            p.d["gates"]["spin"] = n;
            p.mark_dirty();
        }
    }
}
