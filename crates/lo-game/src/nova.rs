//! N.O.V.A. captains (`nova.py`): the roster, the energy, the equipped captain's perks, the recruits and their
//! upgrades.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::shop::Shop;
use lo_core::pyrandom::Random;
use lo_save::Profile;
use serde_json::{Value, json};

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

fn int(v: Option<&Value>) -> i64 {
    num(v) as i64
}

/// `value`: a perk's value (%) at a base tier and level.
pub fn value(d: &Value, kind: &str, base: i64, level: i64) -> f64 {
    let t = &d["skills"][kind];
    let b = t["base"]
        .get((base - 1).max(0) as usize)
        .map_or(0.0, |v| num(Some(v)));
    crate::particle::round2(b + num(t.get("increase")) * (level - 1) as f64)
}

/// `where`: the map's place in the perks ("abg", "gate" or none).
pub fn where_(items: &ItemData, map_id: i64) -> Option<&'static str> {
    let g = items.gate_maps.get(&map_id)?;
    Some(match g.as_str() {
        "alpha" | "beta" | "gamma" => "abg",
        _ => "gate",
    })
}

pub struct Nova {
    /// `new_systems.json` `nova`.
    pub d: Value,
}

impl Nova {
    pub fn load(data: &lo_data::GameData) -> Result<Nova, String> {
        let d = data
            .raw("new_systems.json")
            .map_err(|e| format!("new_systems.json: {e}"))?["nova"]
            .clone();
        Ok(Nova { d })
    }

    fn max_e(&self) -> f64 {
        self.d["max_energy"].as_f64().unwrap_or(0.0)
    }

    fn regen(&self) -> f64 {
        self.d["rest_sec"].as_f64().unwrap_or(0.0)
    }

    fn chip(&self) -> String {
        self.d["chip"].as_str().unwrap_or("").to_string()
    }

    fn ensure(p: &mut Profile) {
        if p.d.get("nova").and_then(Value::as_object).is_none() {
            p.d["nova"] = json!({"roster": [], "active": 0, "next": 1});
        }
    }

    pub fn resume(&self, p: &mut Profile, now: f64) {
        Self::ensure(p);
        let active = int(p.d["nova"].get("active"));
        if active == 0 {
            return;
        }
        if let Some(list) = p.d["nova"]["roster"].as_array_mut() {
            for c in list {
                if int(c.get("id")) == active {
                    c["t"] = json!(now);
                }
            }
        }
        p.mark_dirty();
    }

    fn drain(&self, c: &Value) -> f64 {
        c["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|y| num(self.d["skills"][y["type"].as_str().unwrap_or("")].get("spending")))
            .sum()
    }

    /// `update`: the energy at `now` (an equipped captain spends, a resting one refills).
    fn update(&self, p: &mut Profile, index: usize, now: f64) -> f64 {
        let active = int(p.d["nova"].get("active"));
        let mut c = p.d["nova"]["roster"]
            .get(index)
            .cloned()
            .unwrap_or(json!({}));
        let dt = (now - num(c.get("t"))).max(0.0);
        let (id, energy) = (int(c.get("id")), num(c.get("energy")));
        let energy = if id == active {
            (energy - self.drain(&c) * dt).max(0.0)
        } else {
            (energy + self.regen() * dt).min(self.max_e())
        };
        c["energy"] = json!(energy);
        c["t"] = json!(now);
        p.d["nova"]["roster"][index] = c;
        p.mark_dirty();
        energy
    }

    fn index_of(p: &Profile, cid: i64) -> Option<usize> {
        p.d["nova"]["roster"]
            .as_array()
            .into_iter()
            .flatten()
            .position(|c| int(c.get("id")) == cid)
    }

    fn active_index(&self, p: &Profile) -> Option<usize> {
        let a = int(p.d["nova"].get("active"));
        if a == 0 { None } else { Self::index_of(p, a) }
    }

    /// `working`: the equipped captain whose energy exceeds its cost.
    fn working_index(&self, p: &mut Profile, now: f64) -> Option<usize> {
        let index = self.active_index(p)?;
        let e = self.update(p, index, now);
        let c = &p.d["nova"]["roster"][index];
        (e > self.drain(c)).then_some(index)
    }

    /// `mods`: the equipped captain's perks -> the ship's fields (fraction).
    pub fn mods(&self, items: &ItemData, p: &mut Profile, now: f64) -> Vec<(String, f64)> {
        Self::ensure(p);
        let Some(index) = self.working_index(p, now) else {
            return Vec::new();
        };
        let map_id = int(p.d["position"].get("mapId"));
        let here = where_(items, map_id);
        let c = p.d["nova"]["roster"][index].clone();
        let mut out: Vec<(String, f64)> = Vec::new();
        for y in c["skills"].as_array().into_iter().flatten() {
            let kind = y["type"].as_str().unwrap_or("");
            let Some(e) = self.d["effects"].get(kind).and_then(Value::as_array) else {
                continue;
            };
            let (Some(key), place) = (e[0].as_str(), e[1].as_str().unwrap_or("")) else {
                continue;
            };
            if place == "all" || Some(place) == here || (place == "gate" && here == Some("abg")) {
                let v = value(&self.d, kind, int(y.get("base")), int(y.get("level"))) / 100.0;
                match out.iter_mut().find(|(k, _)| k == key) {
                    Some(row) => row.1 += v,
                    None => out.push((key.to_string(), v)),
                }
            }
        }
        out
    }

    fn hud(&self, p: &mut Profile, now: f64) -> (i64, i64) {
        let Some(index) = self.active_index(p) else {
            return (0, 0);
        };
        let e = self.update(p, index, now);
        (e as i64, self.max_e() as i64)
    }

    /// `energy_cmd`: `EnergyUpdateCommand`.
    pub fn energy_cmd(&self, p: &mut Profile, now: f64) -> Msg {
        Self::ensure(p);
        let active = self.active_index(p);
        let drain = active.map_or(0, |i| self.drain(&p.d["nova"]["roster"][i]) as i64);
        let (energy, max) = self.hud(p, now);
        (
            "EnergyUpdateCommand".to_string(),
            json!({"maxCaptainEnergy": max, "captainEnergyDrain": drain,
                   "currentCaptainEnergy": energy}),
        )
    }

    /// `new_captain`: a recruit of a section -> its id.
    fn new_captain(
        &self,
        p: &mut Profile,
        section: &str,
        rng: &mut Random,
        now: f64,
    ) -> Option<i64> {
        let info = self.d["sections"].get(section)?;
        let pool = info["skills"].as_object()?.clone();
        let keys: Vec<String> = pool.keys().cloned().collect();
        let weights: Vec<f64> = keys.iter().map(|k| num(pool.get(k))).collect();
        let mut perks = rng.choices(&keys, &weights, 1);
        let fallback = self.d["sections"]["captain_captain-gen1-neo"]["skills"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        let rest_pool = if pool.len() > 1 {
            pool.clone()
        } else {
            fallback
        };
        let mut rest: Vec<(String, f64)> = rest_pool
            .iter()
            .filter(|(k, _)| !perks.contains(k))
            .map(|(k, v)| (k.clone(), num(Some(v))))
            .collect();
        while (perks.len() as i64) < int(self.d.get("perk_count")) && !rest.is_empty() {
            let ks: Vec<String> = rest.iter().map(|(k, _)| k.clone()).collect();
            let ws: Vec<f64> = rest.iter().map(|(_, w)| *w).collect();
            let k = rng.choices(&ks, &ws, 1).into_iter().next()?;
            perks.push(k.clone());
            rest.retain(|(x, _)| *x != k);
        }
        let families: Vec<String> = info["families"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let names: Vec<String> = self.d["names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let family = rng.choice(&families).clone();
        let name = rng.choice(&names).clone();
        Self::ensure(p);
        let cid = int(p.d["nova"].get("next")).max(1);
        p.d["nova"]["next"] = json!(cid + 1);
        let mut skills = json!([]);
        for (i, k) in perks.iter().enumerate() {
            let weights: Vec<f64> = self.d["base_weight"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| num(Some(v)))
                .collect();
            let tiers: Vec<i64> = (1..=6).collect();
            let tier = rng.choices(&tiers, &weights, 1)[0];
            skills.as_array_mut().expect("skills").push(json!({
                "id": cid * 10 + i as i64 + 1, "type": k, "base": tier, "level": 1,
            }));
        }
        let c = json!({"id": cid, "section": section, "family": family, "name": name,
                       "energy": self.max_e(), "t": now, "skills": skills});
        p.d["nova"]["roster"]
            .as_array_mut()
            .expect("roster")
            .push(c);
        p.mark_dirty();
        Some(cid)
    }

    /// `hire`: a captain reward (shop, Assembly, Battle Pass).
    #[allow(clippy::too_many_arguments)]
    pub fn hire(
        &self,
        shop: &Shop,
        items: &ItemData,
        p: &mut Profile,
        rng: &mut Random,
        loot: &str,
        n: i64,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        Self::ensure(p);
        let mut msgs = Vec::new();
        let mut extra = 0i64;
        for _ in 0..n {
            let mut section = loot.to_string();
            if let Some(w) = self.d["general"].get(loot).and_then(Value::as_object) {
                let ks: Vec<String> = w.keys().cloned().collect();
                let ws: Vec<f64> = ks.iter().map(|k| num(w.get(k))).collect();
                section = rng
                    .choices(&ks, &ws, 1)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
            }
            if self.d["sections"].get(&section).is_none() {
                log(&format!("   N.O.V.A.: unknown section {loot}"));
                continue;
            }
            if p.d["nova"]["roster"].as_array().map_or(0, Vec::len)
                >= int(self.d.get("max_roster")) as usize
            {
                extra += int(self.d.get("excess_uridium"));
                continue;
            }
            let Some(cid) = self.new_captain(p, &section, rng, now) else {
                continue;
            };
            let c = p.d["nova"]["roster"]
                .as_array()
                .and_then(|a| a.iter().find(|c| int(c.get("id")) == cid))
                .cloned()
                .unwrap_or(json!({}));
            let shown: Vec<String> = c["skills"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|y| {
                    format!(
                        "{} {:.1}%",
                        y["type"].as_str().unwrap_or(""),
                        value(
                            &self.d,
                            y["type"].as_str().unwrap_or(""),
                            int(y.get("base")),
                            1
                        )
                    )
                })
                .collect();
            log(&format!(
                "   N.O.V.A. obtained: {} {} ({}; {})",
                c["name"].as_str().unwrap_or(""),
                c["family"].as_str().unwrap_or(""),
                section,
                shown.join(", ")
            ));
            let (a, b) = items.stm("captain_received_s", &[]);
            msgs.push((a, b));
        }
        if extra > 0 {
            let total = int(p.d["pilot"].get("uridium")) + extra;
            p.d["pilot"]["uridium"] = json!(total);
            p.mark_dirty();
            log(&format!("   N.O.V.A. roster full: {extra} U"));
            msgs.extend(shop.money_msgs(items, p));
            let (a, b) = items.legacy(&format!("0|LM|ST|URI|{extra}|{total}"));
            msgs.push((a.to_string(), b));
        }
        msgs
    }

    /// `costs`: the target level's price.
    fn costs(&self, c: &Value, level: i64) -> Vec<(String, i64)> {
        let Some(row) = self.d["upgrade"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| int(r.get("level")) == level)
        else {
            return Vec::new();
        };
        let mut out = vec![
            ("currency_uridium".to_string(), int(row.get("uridium"))),
            (self.chip(), int(row.get("chip"))),
        ];
        let section = c["section"].as_str().unwrap_or("");
        if self.d["sections"][section]
            .get("calling_chip")
            .is_some_and(lo_core::settings::truthy)
        {
            out.push((
                self.d["calling_chip"].as_str().unwrap_or("").to_string(),
                int(row.get("calling_chip")),
            ));
        }
        out
    }

    fn perk_cmd(&self, c: &Value, y: &Value) -> Value {
        let kind = y["type"].as_str().unwrap_or("");
        let (level, top) = (int(y.get("level")), int(self.d.get("max_level")));
        let mut levels = Vec::new();
        for lv in level..=top {
            let nxt = if lv < top {
                self.costs(c, lv + 1)
            } else {
                self.costs(c, lv)
            };
            levels.push(json!({
                "_": "CaptainPerkUpgradLevelCommand",
                "modifier": value(&self.d, kind, int(y.get("base")), lv),
                "upgradeLevel": lv,
                "costList": cost_list(&nxt),
            }));
        }
        json!({
            "_": "CaptainPerkCommand",
            "perkModifier": value(&self.d, kind, int(y.get("base")), int(y.get("level"))),
            "perkId": y["id"],
            "perkTypeId": format!("perk_{kind}"),
            "perkDrain": self.d["skills"][kind]["spending"],
            "levelMax": top,
            "upgradLevelList": levels,
            "level": int(y.get("level")),
        })
    }

    fn captain_cmd(&self, p: &mut Profile, index: usize, now: f64) -> Value {
        let e = self.update(p, index, now);
        let c = p.d["nova"]["roster"][index].clone();
        let active = int(p.d["nova"].get("active"));
        let perks: Vec<Value> = c["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|y| self.perk_cmd(&c, y))
            .collect();
        json!({
            "_": "CaptainCommand",
            "sellingPrice": self.d["release_chip"],
            "isSelected": int(c.get("id")) == active,
            "sellItemObtained": self.chip(),
            "captainTypeId": c["family"],
            "captainName": c["name"],
            "perkList": perks,
            "maxEnergy": self.max_e(),
            "captainId": c["id"],
            "captainEnergy": e as i64,
        })
    }

    /// `roster_cmd`: `CaptainRosterListCommand`.
    pub fn roster_cmd(&self, p: &mut Profile, now: f64) -> Msg {
        Self::ensure(p);
        let n = p.d["nova"]["roster"].as_array().map_or(0, Vec::len);
        let list: Vec<Value> = (0..n).map(|i| self.captain_cmd(p, i, now)).collect();
        (
            "CaptainRosterListCommand".to_string(),
            json!({"captainList": list}),
        )
    }

    /// `chips_cmd`: `CaptainGetResourcesBackCommand`.
    pub fn chips_cmd(&self, items: &ItemData, p: &Profile) -> Msg {
        let chip = self.chip();
        (
            "CaptainGetResourcesBackCommand".to_string(),
            json!({"amount": crate::inventory::count(items, p, &chip), "lootId": chip}),
        )
    }

    /// `perk_update_cmd`: the N.O.V.A. hint in the player box.
    pub fn perk_update_cmd(&self, p: &mut Profile, now: f64) -> Msg {
        Self::ensure(p);
        let Some(index) = self.working_index(p, now) else {
            return (
                "ActivePerkUpdateCommand".to_string(),
                json!({"activePerkModuleList": []}),
            );
        };
        let c = p.d["nova"]["roster"][index].clone();
        let rows: Vec<Value> = c["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|y| {
                json!({"_": "ActivePerkModule",
                       "perkTypeId": format!("perk_{}", y["type"].as_str().unwrap_or("")),
                       "modifierValue": value(&self.d, y["type"].as_str().unwrap_or(""),
                                              int(y.get("base")), int(y.get("level")))})
            })
            .collect();
        (
            "ActivePerkUpdateCommand".to_string(),
            json!({"activePerkModuleList": rows}),
        )
    }

    /// `handle`: `CaptainActionRequest`.
    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &self,
        f: &Value,
        shop: &Shop,
        items: &ItemData,
        p: &mut Profile,
        now: f64,
        at_station: bool,
        stats: &mut dyn FnMut(&mut Profile) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        Self::ensure(p);
        let cmd = f.get("command").and_then(Value::as_str).unwrap_or("");
        let cid = int(f.get("captainId"));
        if cmd == "getRosterList" {
            return vec![self.roster_cmd(p, now)];
        }
        if cmd == "getResources" {
            return vec![self.chips_cmd(items, p)];
        }
        if cmd == "updateActiveCaptain" {
            let err = if !at_station {
                Some("captain_error_not_near_spacestation")
            } else if cid != 0 && Self::index_of(p, cid).is_none() {
                Some("captain_error_unhandled")
            } else {
                None
            };
            if let Some(err) = err {
                log(&format!("   N.O.V.A. unchanged: {err}"));
                return vec![(
                    "CaptainUpdateActiveBackCommand".to_string(),
                    json!({"result": false, "captainId": cid,
                           "errorId": shop.stack_msg(err),
                    }),
                )];
            }
            let old = self.active_index(p);
            if let Some(i) = old {
                self.update(p, i, now);
            }
            let unequip = old.is_some() && old == Self::index_of(p, cid);
            let new_active = if unequip { 0 } else { cid };
            if let Some(i) = Self::index_of(p, cid) {
                if !unequip {
                    self.update(p, i, now);
                }
            }
            p.d["nova"]["active"] = json!(new_active);
            p.mark_dirty();
            let name = Self::index_of(p, cid)
                .map(|i| {
                    let c = &p.d["nova"]["roster"][i];
                    format!(
                        "{} {}",
                        c["name"].as_str().unwrap_or(""),
                        c["family"].as_str().unwrap_or("")
                    )
                })
                .unwrap_or_default();
            log(&format!(
                "   N.O.V.A. {}",
                if new_active != 0 {
                    format!("equipped: {name}")
                } else {
                    "unequipped".into()
                }
            ));
            let mut out = vec![
                (
                    "CaptainUpdateActiveBackCommand".to_string(),
                    json!({"result": true, "captainId": cid, "errorId": Value::Null}),
                ),
                self.energy_cmd(p, now),
            ];
            out.extend(stats(p));
            return out;
        }
        if cmd == "dismissCaptain" {
            let err = match Self::index_of(p, cid) {
                None => Some("captain_error_unhandled"),
                Some(_) if int(p.d["nova"].get("active")) == cid => {
                    Some("captain_popup_dismiss_active_nova")
                }
                _ => None,
            };
            if let Some(err) = err {
                return vec![(
                    "CaptainDismissBackCommand".to_string(),
                    json!({"errorId": shop.stack_msg(err), "result": false,
                           "captainId": cid}),
                )];
            }
            let index = Self::index_of(p, cid).unwrap_or(0);
            let c = p.d["nova"]["roster"][index].clone();
            if let Some(a) = p.d["nova"]["roster"].as_array_mut() {
                a.remove(index);
            }
            p.mark_dirty();
            let chip = self.chip();
            crate::ranks::add_resource(items, p, &chip, int(self.d.get("release_chip")));
            log(&format!(
                "   N.O.V.A. dismissed: {} {} (+{} Evocation Chip)",
                c["name"].as_str().unwrap_or(""),
                c["family"].as_str().unwrap_or(""),
                int(self.d.get("release_chip"))
            ));
            return vec![
                (
                    "CaptainDismissBackCommand".to_string(),
                    json!({"errorId": Value::Null, "result": true, "captainId": cid}),
                ),
                self.chips_cmd(items, p),
            ];
        }
        if cmd == "upgradePerk" {
            return self.upgrade(
                shop,
                items,
                p,
                cid,
                int(f.get("perkId")),
                int(f.get("upgradeLevel")),
                now,
                stats,
                log,
            );
        }
        log(&format!("   N.O.V.A.: unknown command {cmd:?}"));
        Vec::new()
    }

    /// `upgrade`: a perk level.
    #[allow(clippy::too_many_arguments)]
    fn upgrade(
        &self,
        shop: &Shop,
        items: &ItemData,
        p: &mut Profile,
        cid: i64,
        pid: i64,
        target: i64,
        _now: f64,
        stats: &mut dyn FnMut(&mut Profile) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let back = |ok: bool, err: Option<&str>, lv: i64| {
            (
                "CaptainUpgradPerkBackCommand".to_string(),
                json!({"errorId": err.map(|e| shop.stack_msg(e)),
                       "level": lv, "perkId": pid, "captainId": cid, "result": ok}),
            )
        };
        let Some(index) = Self::index_of(p, cid) else {
            return vec![back(false, Some("captain_error_unhandled"), 0)];
        };
        let c = p.d["nova"]["roster"][index].clone();
        let Some(y) = c["skills"]
            .as_array()
            .and_then(|a| a.iter().find(|y| int(y.get("id")) == pid))
            .cloned()
        else {
            return vec![back(false, Some("captain_error_unhandled"), 0)];
        };
        let level = int(y.get("level"));
        let max = int(self.d.get("max_level"));
        if level + 1 > max {
            return vec![back(
                false,
                Some("captain_hangar_error_perk_lvl_cap"),
                level,
            )];
        }
        let nxt = (level + 1).max((target - 1).min(max));
        let mut need: Vec<(String, i64)> = Vec::new();
        for lv in level + 1..=nxt {
            for (k, v) in self.costs(&c, lv) {
                match need.iter_mut().find(|(x, _)| *x == k) {
                    Some(row) => row.1 += v,
                    None => need.push((k, v)),
                }
            }
        }
        if crate::inventory::spend(
            items,
            p,
            &need,
            "captain_perk_upgrade",
            y["type"].as_str().unwrap_or(""),
        )
        .is_none()
        {
            return vec![back(
                false,
                Some("captain_hangar_error_not_enough_resources"),
                level,
            )];
        }
        if let Some(skills) = p.d["nova"]["roster"][index]["skills"].as_array_mut()
            && let Some(y) = skills.iter_mut().find(|y| int(y.get("id")) == pid)
        {
            y["level"] = json!(nxt);
        }
        p.mark_dirty();
        log(&format!(
            "   N.O.V.A. {}: {} level {nxt} ({:.1}%)",
            c["name"].as_str().unwrap_or(""),
            y["type"].as_str().unwrap_or(""),
            value(
                &self.d,
                y["type"].as_str().unwrap_or(""),
                int(y.get("base")),
                nxt
            )
        ));
        let mut out = vec![back(true, None, nxt), self.chips_cmd(items, p)];
        out.extend(stats(p));
        out
    }
}

fn cost_list(costs: &[(String, i64)]) -> Vec<Value> {
    costs
        .iter()
        .map(|(k, v)| json!({"_": "CaptainPerkUpgradLevelCostCommand", "lootId": k, "amount": v}))
        .collect()
}

/// `nova.value` with the data (for the stats).
pub fn value_at(d: &Value, kind: &str, base: i64, level: i64) -> f64 {
    value(d, kind, base, level)
}
