//! Armory Unlock (`armory.py`): the Lucky Draw and Limited Time Mega Draw. The pools, the cumulative rewards and the
//! rotating ships come from `new_systems.json`'s `armory`; the profile keeps the lock (ship, draws, claimed rewards)
//! and both draw counters.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::items::ItemData;
use crate::ship_module::ShipModules;
use crate::shop::Shop;
use lo_core::pyrandom::Random;
use lo_save::Profile;
use serde_json::{Map, Value, json};

const SPECIAL: i64 = 2;
/// 2026-01-01 00:00 UTC: the start of the Mega Draw periods (adaptation).
const EPOCH: f64 = 1_767_225_600.0;

pub struct Armory {
    /// `new_systems.json`'s `armory`: token, mega_token, period_days, normal, mega, cumulative, ships...
    pub d: Value,
}

impl Armory {
    pub fn load(data: &lo_data::GameData) -> Result<Armory, String> {
        let d = data
            .raw("new_systems.json")
            .map_err(|e| format!("new_systems.json: {e}"))?;
        Ok(Armory {
            d: d["armory"].clone(),
        })
    }

    fn period(&self, now: f64) -> (i64, i64) {
        let p = self.d["period_days"].as_f64().unwrap_or(3.0) * 86400.0;
        let t = now - EPOCH;
        let n = (t / p).floor() as i64;
        (n, (p - (t - n as f64 * p)) as i64)
    }

    /// `rotation`: this period's three ships and the ball (`helios` or `nidhogg`).
    fn rotation(&self, now: f64) -> (Vec<String>, String) {
        let (n, _) = self.period(now);
        let ships: Vec<String> = self.d["ships"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let len = ships.len() as i64;
        let out = (0..3)
            .map(|i| ships[((n * 3 + i) % len) as usize].clone())
            .collect();
        let ball = if n % 2 == 0 { "helios" } else { "nidhogg" };
        (out, ball.to_string())
    }

    /// `fill`: the ship-specific line in the template and the pool's ball; Nidhogg periods swap the Helios items.
    fn fill(&self, loot: &str, ship: &str, ball: &str) -> String {
        let mut s = loot.replace("{top}", ball).replace("{ship}", ship);
        if ball == "nidhogg" {
            for pair in self.d["convert_nidhogg"].as_array().into_iter().flatten() {
                if let (Some(a), Some(b)) = (pair[0].as_str(), pair[1].as_str()) {
                    s = s.replace(a, b);
                }
            }
        }
        s
    }

    fn state<'a>(&self, p: &'a mut Profile) -> &'a mut Map<String, Value> {
        let d = p.d.as_object_mut().expect("profile");
        d.entry("armory")
            .or_insert_with(|| json!({"lock": null, "lucky": 0, "mega": 0}))
            .as_object_mut()
            .expect("armory")
    }

    fn lock(&self, p: &Profile) -> Option<Value> {
        p.d.get("armory")
            .and_then(|a| a.get("lock"))
            .filter(|v| v.is_object())
            .cloned()
    }

    /// `groups`: the three ships, with a locked ship that left the rotation going first.
    fn groups(&self, p: &Profile, now: f64) -> Vec<(String, String)> {
        let (ships, ball) = self.rotation(now);
        let mut out: Vec<(String, String)> = ships.into_iter().map(|s| (s, ball.clone())).collect();
        if let Some(k) = self.lock(p) {
            let ship = k["ship"].as_str().unwrap_or("").to_string();
            let top = k["top"].as_str().unwrap_or("").to_string();
            if !out.contains(&(ship.clone(), top.clone())) {
                out.insert(0, (ship, top));
                out.truncate(3);
            }
        }
        out
    }

    fn selected(&self, p: &Profile, now: f64) -> i64 {
        let Some(k) = self.lock(p) else {
            return 0;
        };
        let ship = k["ship"].as_str().unwrap_or("");
        let top = k["top"].as_str().unwrap_or("");
        self.groups(p, now)
            .iter()
            .position(|g| g.0 == ship && g.1 == top)
            .map_or(0, |i| i as i64 + 1)
    }

    fn claims(&self, p: &Profile, ship: &str, ball: &str) -> Vec<Value> {
        let k = self.lock(p);
        let mine = k
            .as_ref()
            .is_some_and(|k| k["ship"].as_str() == Some(ship) && k["top"].as_str() == Some(ball));
        let rows = self.d["cumulative"].as_array().cloned().unwrap_or_default();
        let top_n = rows.last().and_then(|r| r[1].as_i64()).unwrap_or(0);
        let n = if mine {
            self.lock(p)
                .and_then(|k| k["spin"].as_i64())
                .unwrap_or(0)
                .min(top_n)
        } else {
            0
        };
        let claimed: Vec<i64> = k
            .as_ref()
            .and_then(|k| k["claimed"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_i64)
            .collect();
        rows.iter()
            .map(|r| {
                let idx = r[0].as_i64().unwrap_or(0);
                let need = r[1].as_i64().unwrap_or(0);
                let got = mine && claimed.contains(&idx);
                json!({
                    "_": "ArmoryUnlockClaimInfoCommand",
                    "claimed": got,
                    "special": r[4],
                    "index": idx,
                    "canClaim": mine && !got && n >= need,
                    "currentProgress": n,
                    "desc": "",
                    "lootId": self.fill(r[2].as_str().unwrap_or(""), ship, ball),
                    "progressQuantity": need,
                    "lootAmount": r[3],
                })
            })
            .collect()
    }

    fn all_claimed(&self, p: &Profile) -> bool {
        let Some(k) = self.lock(p) else {
            return true;
        };
        let claimed: Vec<i64> = k["claimed"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        self.d["cumulative"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|r| r[0].as_i64().is_some_and(|i| claimed.contains(&i)))
    }

    #[allow(clippy::too_many_arguments)]
    fn show_list(
        &self,
        rows: &Value,
        group: i64,
        ship: &str,
        ball: &str,
        res: &str,
        p: &Profile,
        items: &ItemData,
    ) -> Value {
        let show: Vec<Value> = rows["display"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                json!({
                    "_": "ArmoryUnlockLootShowCommand",
                    "lootAmount": r[1],
                    "bg": r[2],
                    "lootId": self.fill(r[0].as_str().unwrap_or(""), ship, ball),
                    "showShipIcon": r[4],
                    "line": r[3],
                })
            })
            .collect();
        let prob: Vec<Value> = rows["probability"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                json!({
                    "_": "LootProbabilityModule",
                    "maxLootAmount": r[2],
                    "minLootAmount": r[1],
                    "probabilityPercentage": r[3].as_f64().unwrap_or(0.0),
                    "lootId": self.fill(r[0].as_str().unwrap_or(""), ship, ball),
                })
            })
            .collect();
        json!({
            "_": "ArmoryUnlockLootShowListCommand",
            "showLootCommandList": show,
            "group": group,
            "claimInfoCommandList": [],
            "shipLootId": if ship.is_empty() { String::new() } else { format!("ship_{ship}") },
            "probabilityModuleList": prob,
            "resourceLootId": res,
            "resourceAmount": crate::inventory::count(items, p, res),
        })
    }

    /// `info_cmd`: `ArmoryUnlockInfoCommand`.
    pub fn info_cmd(&self, p: &Profile, items: &ItemData, now: f64) -> Msg {
        let groups = self.groups(p, now);
        let sel = self.selected(p, now);
        let (_, remain) = self.period(now);
        let specials: Vec<Value> = groups
            .iter()
            .enumerate()
            .map(|(i, (s, t))| {
                self.show_list(
                    &self.d["mega"],
                    i as i64 + 1,
                    s,
                    t,
                    self.d["mega_token"].as_str().unwrap_or(""),
                    p,
                    items,
                )
            })
            .collect();
        let claim_groups: Vec<Value> = groups
            .iter()
            .enumerate()
            .map(|(i, (s, t))| {
                json!({
                    "_": "ArmoryUnlockClaimInfoGroupCommand",
                    "claimInfoCommandList": self.claims(p, s, t),
                    "group": i as i64 + 1,
                })
            })
            .collect();
        let selected_claims = if sel > 0 {
            let (s, t) = &groups[sel as usize - 1];
            self.claims(p, s, t)
        } else {
            Vec::new()
        };
        (
            "ArmoryUnlockInfoCommand".to_string(),
            json!({
                "normal": self.show_list(
                    &self.d["normal"], 1, "", "helios",
                    self.d["token"].as_str().unwrap_or(""), p, items),
                "specials": specials,
                "claimInfoGroupCommands": claim_groups,
                "selectedClaimInfoGroupCommand": selected_claims,
                "canReset": self.all_claimed(p),
                "eventRemainSeconds": remain,
                "selectedGroup": sel,
            }),
        )
    }

    /// `select`: lock a Mega Draw ship (`ArmoryUnlockSelectGroupRequest`).
    pub fn select(
        &self,
        p: &mut Profile,
        items: &ItemData,
        now: f64,
        group: i64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let groups = self.groups(p, now);
        if !(1..=groups.len() as i64).contains(&group) {
            return vec![self.info_cmd(p, items, now)];
        }
        let (ship, ball) = groups[group as usize - 1].clone();
        let k = self.lock(p);
        if let Some(k) = &k {
            if (k["ship"].as_str(), k["top"].as_str()) != (Some(ship.as_str()), Some(ball.as_str()))
                && !self.all_claimed(p)
            {
                log(&format!(
                    "   Armory: ship cannot change, cumulative rewards not claimed ({})",
                    k["ship"].as_str().unwrap_or("")
                ));
                let (n, m) = items.legacy("0|A|STM|armoryunlock_draw_prompt");
                return vec![(n.to_string(), m), self.info_cmd(p, items, now)];
            }
        }
        if k.as_ref().is_none_or(|k| {
            (k["ship"].as_str(), k["top"].as_str()) != (Some(ship.as_str()), Some(ball.as_str()))
        }) {
            self.state(p).insert(
                "lock".into(),
                json!({"ship": ship, "top": ball, "spin": 0, "claimed": []}),
            );
            p.mark_dirty();
            log(&format!("   Armory: Mega Draw ship {ship} ({ball})"));
        }
        vec![self.info_cmd(p, items, now)]
    }

    /// `pick`: one draw from the pool's weighted rows -> (loot, amount).
    fn pick(&self, rows: &Value, ship: &str, ball: &str, rng: &mut Random) -> (String, i64) {
        let rows = rows.as_array().cloned().unwrap_or_default();
        let idx: Vec<usize> = (0..rows.len()).collect();
        let weights: Vec<f64> = rows.iter().map(|r| r[3].as_f64().unwrap_or(0.0)).collect();
        let i = rng.choices(&idx, &weights, 1)[0];
        let r = &rows[i];
        (
            self.fill(r[0].as_str().unwrap_or(""), ship, ball),
            rng.randint(r[1].as_i64().unwrap_or(1), r[2].as_i64().unwrap_or(1)),
        )
    }

    /// `draw`: one or ten draws with Lucky/Mega Armory tokens (`ArmoryUnlockDrawRequest`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        shop: &Shop,
        items: &ItemData,
        modules: &ShipModules,
        skills: &crate::skill_tree::SkillTree,
        settings: &lo_core::settings::Settings,
        cal: Option<&EventCalendar>,
        p: &mut Profile,
        rng: &mut Random,
        menu: &Map<String, Value>,
        now: f64,
        count: i64,
        kind: i64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let count = if count >= 10 { 10 } else { 1 };
        let res = if kind == SPECIAL {
            self.d["mega_token"].as_str().unwrap_or("")
        } else {
            self.d["token"].as_str().unwrap_or("")
        };
        if kind == SPECIAL {
            let k = self.lock(p);
            if k.is_none() {
                log("   Armory: ship was not locked for the Mega Draw");
                return vec![self.info_cmd(p, items, now)];
            }
            let top_n = self.d["cumulative"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|r| r[1].as_i64())
                .unwrap_or(0);
            if k.as_ref().and_then(|k| k["spin"].as_i64()).unwrap_or(0) >= top_n
                && !self.all_claimed(p)
            {
                let (n, m) = items.legacy("0|A|STM|armoryunlock_draw_prompt");
                return vec![(n.to_string(), m), self.info_cmd(p, items, now)];
            }
        }
        let have = crate::inventory::count(items, p, res);
        if have < count {
            log(&format!(
                "   Armory: not enough tokens ({res} {have} < {count})"
            ));
            let (n, m) = items.legacy("0|A|STM|ttip_not_enough_resources");
            return vec![(n.to_string(), m), self.info_cmd(p, items, now)];
        }
        crate::inventory::spend(
            items,
            p,
            &[(res.to_string(), count)],
            "armory_unlock_draw",
            "",
        );
        let (ship, ball) = if kind == SPECIAL {
            self.lock(p)
                .map_or((String::new(), "helios".to_string()), |k| {
                    (
                        k["ship"].as_str().unwrap_or("").to_string(),
                        k["top"].as_str().unwrap_or("helios").to_string(),
                    )
                })
        } else {
            (String::new(), "helios".to_string())
        };
        let rows = if kind == SPECIAL {
            &self.d["mega"]["probability"]
        } else {
            &self.d["normal"]["probability"]
        };
        let got: Vec<(String, i64)> = (0..count)
            .map(|_| self.pick(rows, &ship, &ball, rng))
            .collect();
        if kind == SPECIAL {
            if let Some(k) = self.state(p).get_mut("lock").and_then(Value::as_object_mut) {
                let spin = k.get("spin").and_then(Value::as_i64).unwrap_or(0) + count;
                k.insert("spin".into(), json!(spin));
            }
            let mega = self
                .state(p)
                .get("mega")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                + count;
            self.state(p).insert("mega".into(), json!(mega));
        } else {
            let lucky = self
                .state(p)
                .get("lucky")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                + count;
            self.state(p).insert("lucky".into(), json!(lucky));
        }
        p.mark_dirty();
        let mut total: Vec<(String, i64)> = Vec::new();
        for (loot, n) in &got {
            match total.iter_mut().find(|(l, _)| l == loot) {
                Some((_, n0)) => *n0 += n,
                None => total.push((loot.clone(), *n)),
            }
        }
        let mut msgs: Vec<Msg> = vec![(
            "ArmoryUnlockDrawCommand".to_string(),
            json!({
                "count": count,
                "type": kind,
                "rewardModuleList": got
                    .iter()
                    .map(|(l, n)| json!({"_": "RewardModule", "lootId": l, "amount": n}))
                    .collect::<Vec<_>>(),
            }),
        )];
        for (loot, n) in &total {
            msgs.extend(
                shop.reward(
                    items, modules, skills, settings, cal, p, rng, menu, loot, *n, 1, now, log,
                )
                .unwrap_or_default(),
            );
        }
        let text = total
            .iter()
            .map(|(l, n)| {
                let short = l.rsplit_once('_').map_or(l.as_str(), |(_, s)| s);
                format!("{short} x{n}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        log(&format!(
            "   Armory {} x{count}: {text}",
            if kind == SPECIAL {
                "Mega Draw"
            } else {
                "Lucky Draw"
            }
        ));
        msgs.push(self.info_cmd(p, items, now));
        msgs
    }

    /// `claim`: a cumulative reward of the locked ship (`ArmoryUnlockClaimRequest`).
    #[allow(clippy::too_many_arguments)]
    pub fn claim(
        &self,
        shop: &Shop,
        items: &ItemData,
        modules: &ShipModules,
        skills: &crate::skill_tree::SkillTree,
        settings: &lo_core::settings::Settings,
        cal: Option<&EventCalendar>,
        p: &mut Profile,
        rng: &mut Random,
        menu: &Map<String, Value>,
        now: f64,
        index: i64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let k = self.lock(p);
        let rows = self.d["cumulative"].as_array().cloned().unwrap_or_default();
        let row = rows.iter().find(|r| r[0].as_i64() == Some(index)).cloned();
        let claimed: Vec<i64> = k
            .as_ref()
            .and_then(|k| k["claimed"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_i64)
            .collect();
        let refusal = |ok: bool| {
            (
                "ArmoryUnlockClaimCommand".to_string(),
                json!({"claimed": ok, "index": index}),
            )
        };
        let Some((k, row)) = k.zip(row) else {
            return vec![refusal(false), self.info_cmd(p, items, now)];
        };
        let need = row[1].as_i64().unwrap_or(0);
        let spin = k["spin"].as_i64().unwrap_or(0);
        if claimed.contains(&index) || spin < need {
            return vec![refusal(false), self.info_cmd(p, items, now)];
        }
        let ship = k["ship"].as_str().unwrap_or("");
        let ball = k["top"].as_str().unwrap_or("");
        let loot = self.fill(row[2].as_str().unwrap_or(""), ship, ball);
        let amount = row[3].as_i64().unwrap_or(1);
        if let Some(k) = self.state(p).get_mut("lock").and_then(Value::as_object_mut) {
            if let Some(a) = k.get_mut("claimed").and_then(Value::as_array_mut) {
                a.push(json!(index));
            }
        }
        p.mark_dirty();
        let mut msgs = vec![refusal(true)];
        msgs.extend(
            shop.reward(
                items, modules, skills, settings, cal, p, rng, menu, &loot, amount, 1, now, log,
            )
            .unwrap_or_default(),
        );
        log(&format!(
            "   Armory cumulative reward {index} ({need} draws): {loot} x{amount}"
        ));
        msgs.push(self.info_cmd(p, items, now));
        msgs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armory() -> Armory {
        let data = lo_data::GameData::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../data")
                .canonicalize()
                .expect("data folder"),
            None,
        );
        Armory::load(&data).expect("armory")
    }

    #[test]
    fn fill_swaps_the_period_values() {
        let a = armory();
        assert_eq!(
            a.fill(
                "equipment_weapon_cannon_ul-{top}-{ship}",
                "goliath-plus",
                "helios"
            ),
            "equipment_weapon_cannon_ul-helios-goliath-plus"
        );
        assert_eq!(
            a.fill("equipment_weapon_cannon_ep-helios", "cyborg", "nidhogg"),
            "equipment_weapon_cannon_ep-nidhogg"
        );
        assert_eq!(
            a.fill("equipment_cannon_shield_mr-t05", "cyborg", "nidhogg"),
            "equipment_cannon_shield_mr-c05"
        );
    }

    #[test]
    fn rotation_gives_three_ships_and_alternates_the_ball() {
        let a = armory();
        let (ships, ball) = a.rotation(1_800_000_000.0);
        assert_eq!(ships.len(), 3);
        assert!(ball == "helios" || ball == "nidhogg");
        assert!(ships.iter().all(|s| !s.is_empty()));
    }
}
