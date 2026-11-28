//! Fever, the Ship Boost Event (`fever.py`): the weekly slots, their ships and effects, the window and the bonus on
//! the ship while the player's ship and map match.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::map_links::MapLinks;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

/// `EVENT`: the calendar's key.
pub const EVENT: &str = "fever";

/// The client's effect name -> the ship field (`MODS`).
fn mods_key(attr: &str) -> Option<&'static str> {
    Some(match attr.to_uppercase().as_str() {
        "SHIELD" => "shield",
        "SPEED" => "speed",
        "EVASION" => "evasion",
        "HITPOINTS" => "hp",
        "DAMAGE_NPC" | "DAMAGE" => "npc",
        "ABILITY_COOLDOWN_TIME" => "cooldown",
        "EXPERIENCE_POINTS" => "ep",
        "HONOUR_POINTS" => "honor",
        "LASER_HIT_CHANCE" => "laser_hit_chance",
        "ROCKET_DAMAGE" => "rocket",
        "LASER_DAMAGE_PLAYER" => "laser",
        _ => return None,
    })
}

fn hm(s: &str) -> i64 {
    let Some((h, m)) = s.split_once(':') else {
        return 0;
    };
    let h = h.trim().parse::<i64>().unwrap_or(0);
    let m = m.trim().parse::<i64>().unwrap_or(0);
    h * 60 + m
}

fn date(now: f64) -> Option<chrono::NaiveDate> {
    lo_core::pytime::from_timestamp(now).map(|t| t.date())
}

fn minutes(now: f64) -> f64 {
    lo_core::pytime::from_timestamp(now).map_or(0.0, |t| {
        use chrono::Timelike;
        t.hour() as f64 * 60.0 + t.minute() as f64 + t.second() as f64 / 60.0
    })
}

fn weekday(now: f64) -> i64 {
    lo_core::pytime::from_timestamp(now).map_or(1, |t| {
        use chrono::Datelike;
        i64::from(t.weekday().number_from_monday())
    })
}

pub struct Fever {
    /// `extra_events.json` `fever`.
    pub d: Value,
}

impl Fever {
    pub fn load(data: &GameData) -> Result<Fever, String> {
        let d = data
            .raw("extra_events.json")
            .map(|v| v["fever"].clone())
            .unwrap_or(Value::Null);
        Ok(Fever { d })
    }

    /// `cfg`: the running date-ranged set (repeats every 52 weeks) or the default set.
    fn cfg(&self, now: f64) -> Value {
        let Some(d) = date(now) else {
            return self.d.clone();
        };
        for s in self
            .d
            .get("sets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(start), Some(bit)) = (
                s.get("start").and_then(Value::as_str),
                s.get("bit").and_then(Value::as_str),
            ) else {
                continue;
            };
            let (Ok(a), Ok(b)) = (
                chrono::NaiveDate::parse_from_str(start, "%Y-%m-%d"),
                chrono::NaiveDate::parse_from_str(bit, "%Y-%m-%d"),
            ) else {
                continue;
            };
            let days = (d - a).num_days();
            if d >= a && days % 364 <= (b - a).num_days() {
                return s.clone();
            }
        }
        self.d.clone()
    }

    /// `_day_slots`: that day's slots (day 1 = Monday), earliest first.
    fn day_slots(&self, now: f64) -> Vec<Value> {
        let cfg = self.cfg(now);
        let wd = weekday(now);
        let mut slots: Vec<Value> = cfg
            .get("days")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|s| s.get("day").and_then(Value::as_i64) == Some(wd))
            .cloned()
            .collect();
        slots.sort_by_key(|s| hm(s.get("start").and_then(Value::as_str).unwrap_or("")));
        slots
    }

    /// `slot_for`: the slot running now, else today's next, else tomorrow's first.
    fn slot_for(&self, now: f64) -> Option<Value> {
        let mins = minutes(now);
        let slots = self.day_slots(now);
        for s in &slots {
            let a = hm(s.get("start").and_then(Value::as_str).unwrap_or(""));
            let mut b = hm(s.get("bit").and_then(Value::as_str).unwrap_or(""));
            if b <= a {
                b += 1440;
            }
            if a as f64 <= mins && mins < b as f64 {
                return Some(s.clone());
            }
        }
        if let Some(s) = slots
            .iter()
            .find(|s| hm(s.get("start").and_then(Value::as_str).unwrap_or("")) as f64 > mins)
        {
            return Some(s.clone());
        }
        let tomorrow = lo_core::pytime::from_timestamp(now)
            .and_then(|t| t.date().succ_opt().and_then(|d| d.and_hms_opt(12, 0, 0)))
            .map(lo_core::pytime::timestamp)
            .unwrap_or(now + 86400.0);
        self.day_slots(tomorrow).into_iter().next()
    }

    /// `window`: (running now, seconds until the window changes).
    pub fn window(&self, now: f64) -> (bool, i64) {
        let mins = minutes(now);
        let Some(s) = self.slot_for(now) else {
            return (false, 86400);
        };
        let a = hm(s.get("start").and_then(Value::as_str).unwrap_or(""));
        let mut b = hm(s.get("bit").and_then(Value::as_str).unwrap_or(""));
        if b <= a {
            b += 1440;
        }
        let today = self.day_slots(now);
        if !today.iter().any(|x| x == &s) {
            return (false, ((1440.0 - mins + a as f64) * 60.0) as i64);
        }
        if a as f64 <= mins && mins < b as f64 {
            return (true, ((b as f64 - mins) * 60.0) as i64);
        }
        (false, ((a as f64 - mins) * 60.0) as i64)
    }

    /// `ship_matches`: the slot's displayed ship names at the start of the ship's loot id.
    fn ship_matches(slot: &Value, loot: &str) -> bool {
        let base = loot.strip_prefix("ship_").unwrap_or(loot);
        slot.get("ships")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|n| base.starts_with(&n.to_lowercase().replace(' ', "-")))
    }

    /// `map_matches`: the map class in the set's maps (or the map id in its ids).
    fn map_matches(&self, links: &MapLinks, map_id: i64, now: f64) -> bool {
        let c = self.cfg(now);
        let class = links.map_class(map_id);
        c.get("maps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|m| m.as_str() == Some(class.as_str()))
            || c.get("map_ids")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .any(|m| m.as_i64() == Some(map_id))
    }

    /// `enabled`: the event is open.
    pub fn enabled(&self, cal: &EventCalendar, now: f64) -> bool {
        cal.is_active(EVENT, now)
    }

    /// `active`: the event is open and a slot is running.
    fn active(&self, cal: &EventCalendar, now: f64) -> bool {
        self.enabled(cal, now) && self.window(now).0
    }

    /// `boosted`: Fever applies to the player's ship now (day, hour, ship, map).
    fn boosted(&self, cal: &EventCalendar, links: &MapLinks, p: &Profile, now: f64) -> bool {
        let Some(s) = self.slot_for(now) else {
            return false;
        };
        self.active(cal, now)
            && Self::ship_matches(&s, p.ship(None)["lootId"].as_str().unwrap_or(""))
            && self.map_matches(
                links,
                p.d["position"]
                    .get("mapId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                now,
            )
    }

    /// `compute`: the effects on the ship.
    fn compute(
        &self,
        cal: &EventCalendar,
        links: &MapLinks,
        p: &Profile,
        now: f64,
    ) -> std::collections::HashMap<String, f64> {
        let mut out = std::collections::HashMap::new();
        if !self.boosted(cal, links, p, now) {
            return out;
        }
        let Some(s) = self.slot_for(now) else {
            return out;
        };
        for (a, v) in s
            .get("effects")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if let Some(k) = mods_key(a) {
                *out.entry(k.to_string()).or_insert(0.0) += v.as_f64().unwrap_or(0.0) / 100.0;
            }
        }
        out
    }

    /// `module`: a `ShipBoostEventModule`.
    fn module(&self, s: &Value, now: f64) -> Value {
        let cfg = self.cfg(now);
        json!({
            "_": "ShipBoostEventModule",
            "day": s.get("day"),
            "startTime": s.get("start"),
            "endTime": s.get("bit"),
            "shipTypes": s.get("ships").cloned().unwrap_or(json!([])),
            "eventNameTextKeys": cfg.get("events").cloned().unwrap_or(json!([])),
            "attributeBoosts": s.get("effects").and_then(Value::as_object).into_iter().flatten()
                .map(|(a, v)| json!({"_": "ShipBoostEventAttributeModule", "attribute": a,
                                     "boostValue": v.as_f64().unwrap_or(0.0)}))
                .collect::<Vec<_>>(),
        })
    }

    /// `update_cmd`: `ShipBoostEventUpdateInfoCommand`.
    fn update_cmd(&self, cal: &EventCalendar, links: &MapLinks, p: &Profile, now: f64) -> Value {
        let (on, left) = self.window(now);
        json!({
            "_": "ShipBoostEventUpdateInfoCommand",
            "currentSlot": self.slot_for(now).map(|s| self.module(&s, now)),
            "timeToWindowChange": left,
            "isBoostActive": on && self.enabled(cal, now),
            "boostInfo": {"_": "ShipBoostEventBoostInfoCommand",
                          "isShipBoosted": self.boosted(cal, links, p, now)},
        })
    }

    /// `info_cmd`: `ShipBoostEventInfoCommand`.
    fn info_cmd(&self, cal: &EventCalendar, links: &MapLinks, p: &Profile, now: f64) -> Msg {
        let cfg = self.cfg(now);
        let slots: Vec<Value> = cfg
            .get("days")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|s| self.module(s, now))
            .collect();
        (
            "ShipBoostEventInfoCommand".to_string(),
            json!({"shipBoostSlots": slots,
                   "boostUpdateInfo": self.update_cmd(cal, links, p, now)}),
        )
    }

    /// `login_msgs`: the window and the bonus, when the event is open.
    pub fn login_msgs(
        &self,
        cal: &EventCalendar,
        links: &MapLinks,
        p: &mut Profile,
        now: f64,
    ) -> Vec<Msg> {
        if !self.enabled(cal, now) {
            return Vec::new();
        }
        p.event_mods = self.compute(cal, links, p, now);
        vec![self.info_cmd(cal, links, p, now)]
    }

    /// `tick`: the window's changes and the bonus on the ship.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &self,
        cal: &EventCalendar,
        links: &MapLinks,
        shop: &crate::shop::Shop,
        items: &crate::items::ItemData,
        modules: &crate::ship_module::ShipModules,
        skills: &crate::skill_tree::SkillTree,
        settings: &lo_core::settings::Settings,
        p: &mut Profile,
        rng: &mut lo_core::pyrandom::Random,
        state: &mut Option<(bool, bool)>,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        if !self.enabled(cal, now) {
            p.event_mods.clear();
            return Vec::new();
        }
        let on = self.active(cal, now);
        let b = self.boosted(cal, links, p, now);
        p.event_mods = self.compute(cal, links, p, now);
        let mut msgs = Vec::new();
        if let Some((was, boosted_was)) = *state {
            if on != was {
                let key = if on {
                    "ship_boost_announcement_active"
                } else {
                    "ship_boost_announcement_inactive"
                };
                let (n, m) = items.stm(key, &[]);
                msgs.push((n, m));
                msgs.push(self.info_cmd(cal, links, p, now));
                log(&format!(
                    "   Fever {}",
                    if on { "started" } else { "finished" }
                ));
            }
            if b != boosted_was {
                if on == was {
                    msgs.push(self.info_cmd(cal, links, p, now));
                }
                msgs.extend(crate::stats::apply_stats(
                    items,
                    modules,
                    skills,
                    settings,
                    p,
                    rng,
                    now,
                    Some(cal),
                ));
            }
        }
        *state = Some((on, b));
        let _ = shop;
        msgs
    }

    /// `free_repair`: Fever's free repair at death (the world's hook).
    pub fn free_repair(p: &Profile) -> bool {
        !p.event_mods.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lo_data::GameData;
    use serde_json::Value;
    use std::path::Path;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
    }

    #[test]
    fn same_as_openorbit() {
        let data = GameData::new(root().join("data"), None);
        let fever = Fever::load(&data).expect("fever");
        let links = MapLinks::load(&data).expect("links");
        let fx: Value = serde_json::from_str(
            &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/fever.json"))
                .expect("fixture"),
        )
        .expect("json");
        for c in fx["cases"].as_array().unwrap() {
            let now = c["now"].as_f64().unwrap();
            assert_eq!(
                fever.cfg(now).get("start").and_then(Value::as_str),
                c["cfg"].as_str(),
                "cfg {now}"
            );
            let s = fever.slot_for(now);
            match c["slot"].as_object() {
                None => assert!(s.is_none(), "slot {now}"),
                Some(w) => {
                    let s = s.as_ref().unwrap_or_else(|| panic!("slot expected {now}"));
                    assert_eq!(s["day"].as_i64(), w["day"].as_i64(), "day {now}");
                    assert_eq!(s["start"].as_str(), w["start"].as_str(), "start {now}");
                    assert_eq!(s["bit"].as_str(), w["bit"].as_str(), "bit {now}");
                }
            }
            assert_eq!(
                fever.window(now),
                (
                    c["window"][0].as_bool().unwrap(),
                    c["window"][1].as_i64().unwrap()
                ),
                "window {now}"
            );
            if let Some(s) = s.as_ref() {
                for pair in c["ships"].as_array().unwrap() {
                    let loot = pair[0].as_str().unwrap();
                    assert_eq!(
                        Fever::ship_matches(s, loot),
                        pair[1].as_bool().unwrap(),
                        "ship {loot} {now}"
                    );
                }
            }
            for pair in c["maps"].as_array().unwrap() {
                let id = pair[0].as_i64().unwrap();
                assert_eq!(
                    fever.map_matches(&links, id, now),
                    pair[1].as_bool().unwrap(),
                    "map {id} {now}"
                );
            }
        }
    }
}
