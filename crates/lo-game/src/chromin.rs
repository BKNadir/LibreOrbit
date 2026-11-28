//! Chromin Rush (`chromin.py`): the event's currency, its cap (the excess becomes credits while it runs) and the
//! honor at the end. The boxes dropped by the Galaxy Gates' aliens come with the world.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::items::ItemData;
use crate::shop::Shop;
use lo_core::pyrandom::Random;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

/// `LOOT`: the event's currency.
pub const LOOT: &str = "resource_collectable_chromin";
/// `EVENT`: the calendar's key.
pub const EVENT: &str = "chromin";

pub struct Chromin {
    /// `extra_events.json` `chromin`.
    d: Value,
}

impl Chromin {
    pub fn load(data: &GameData) -> Result<Chromin, String> {
        let d = data
            .raw("extra_events.json")
            .map(|v| v["chromin"].clone())
            .unwrap_or(Value::Null);
        Ok(Chromin { d })
    }

    fn cap(&self) -> i64 {
        self.d
            .get("maximum")
            .and_then(Value::as_i64)
            .unwrap_or(160_000)
    }

    fn credits_per(&self) -> f64 {
        self.d
            .get("credit_ratio")
            .and_then(Value::as_f64)
            .unwrap_or(1.0)
    }

    fn honor_per(&self) -> f64 {
        self.d
            .get("honor_ratio")
            .and_then(Value::as_f64)
            .unwrap_or(0.05)
    }

    /// `active`: the event is open.
    pub fn active(&self, cal: &EventCalendar, now: f64) -> bool {
        cal.is_active(EVENT, now)
    }

    fn amount(&self, p: &Profile) -> f64 {
        p.resource(LOOT)
    }

    /// `update_cmd`: `ChrominUpdateCommand`.
    pub fn update_cmd(&self, p: &Profile) -> Msg {
        (
            "ChrominUpdateCommand".to_string(),
            json!({"currentAmt": self.amount(p) as i64, "maxAmt": self.cap()}),
        )
    }

    /// `login_msgs`: the counter while the event runs or the player holds some.
    pub fn login_msgs(&self, cal: &EventCalendar, p: &Profile, now: f64) -> Vec<Msg> {
        if self.active(cal, now) || self.amount(p) > 0.0 {
            vec![self.update_cmd(p)]
        } else {
            Vec::new()
        }
    }

    /// `st`: the event's record (`period` and `cap_warning`).
    fn st<'a>(&self, p: &'a mut Profile) -> &'a mut serde_json::Map<String, Value> {
        if p.d.get("chromin").and_then(Value::as_object).is_none() {
            p.d["chromin"] = json!({});
        }
        p.d["chromin"].as_object_mut().expect("chromin")
    }

    /// `gain`: Chromin to the storage up to the cap; the excess into credits while the event runs.
    #[allow(clippy::too_many_arguments)]
    pub fn gain(
        &self,
        shop: &Shop,
        items: &ItemData,
        modules: &crate::ship_module::ShipModules,
        cal: &EventCalendar,
        p: &mut Profile,
        rng: &mut Random,
        now: f64,
        n: i64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let have = self.amount(p);
        let room = (self.cap() as f64 - have).max(0.0);
        let got = (n as f64).min(room);
        let extra = (n as f64 - room).max(0.0);
        let mut msgs = Vec::new();
        if got > 0.0 {
            let total = crate::ranks::add_resource(items, p, LOOT, got as i64);
            msgs.extend(shop.resource_msgs(items, modules, p, rng, LOOT, total, got as i64));
        }
        if self.active(cal, now) && self.st(p).get("period").is_none_or(Value::is_null) {
            let start = cal.period(EVENT, now).map_or(now, |(a, _)| a);
            self.st(p).insert("period".into(), json!(start));
            p.mark_dirty();
        }
        if extra > 0.0 && self.active(cal, now) {
            let cr = (extra * self.credits_per()) as i64;
            let total = p.d["pilot"]
                .get("credits")
                .and_then(Value::as_f64)
                .unwrap_or(0.0) as i64
                + cr;
            p.d["pilot"]["credits"] = json!(total);
            p.mark_dirty();
            msgs.extend(shop.money_msgs(items, p));
            let (name, line) = items.legacy(&format!("0|LM|ST|CRE|{cr}|{total}"));
            msgs.push((name.to_string(), line));
            crate::ranks::note(p, "history_chromin_compensation", "", cr, Some(now));
            log(&format!(
                "   Chromin cap: {extra} excess converted to {cr} credits"
            ));
        }
        if have + got >= self.cap() as f64
            && !self
                .st(p)
                .get("cap_warning")
                .is_some_and(lo_core::settings::truthy)
        {
            self.st(p).insert("cap_warning".into(), json!(true));
            p.mark_dirty();
            let (name, line) = items.legacy("0|A|STM|msg_event_chromin_max_quantity_reached");
            msgs.push((name.to_string(), line));
        }
        msgs.push(self.update_cmd(p));
        msgs
    }

    /// `tick`: when the event has ended, the remaining Chromin becomes honor (once).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &self,
        shop: &Shop,
        items: &ItemData,
        modules: &crate::ship_module::ShipModules,
        cal: &EventCalendar,
        p: &mut Profile,
        rng: &mut Random,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        if self.active(cal, now) || self.st(p).get("period").is_none_or(Value::is_null) {
            return Vec::new();
        }
        let n = self.amount(p) as i64;
        let mut msgs = Vec::new();
        if n > 0 {
            let hon = (n as f64 * self.honor_per()) as i64;
            crate::ranks::add_resource(items, p, LOOT, -n);
            let total = p.d["pilot"]["honourPoints"].as_f64().unwrap_or(0.0) as i64 + hon;
            p.d["pilot"]["honourPoints"] = json!(total);
            p.mark_dirty();
            msgs.extend(shop.resource_msgs(items, modules, p, rng, LOOT, 0, -n));
            let (name, line) = items.legacy(&format!("0|LM|ST|HON|{hon}|{total}"));
            msgs.push((name.to_string(), line));
            crate::ranks::note(
                p,
                "history_msg_event_chromin_honor_converted",
                "",
                hon,
                Some(now),
            );
            log(&format!(
                "   Chromin Rush ended: {n} Chromin -> {hon} honor"
            ));
        }
        self.st(p).clear();
        p.mark_dirty();
        msgs.push(self.update_cmd(p));
        msgs
    }
}

/// `active`: the module-level helper used by other systems.
pub fn active(cal: &EventCalendar, now: f64) -> bool {
    cal.is_active(EVENT, now)
}

/// `box_for`: the Chromin box of a gate alien -> (box type, amount) or `None` (with the world).
pub fn box_for(d: &Value, npc: &Value, gate: &str) -> Option<(String, i64)> {
    let total = d.get("gates")?.get(gate)?.as_f64()?;
    if total <= 0.0 {
        return None;
    }
    let strength = npc.get("hp").and_then(Value::as_f64).unwrap_or(0.0)
        + npc.get("shield").and_then(Value::as_f64).unwrap_or(0.0);
    let per_gate = d.get("per_gate").and_then(Value::as_f64).unwrap_or(2700.0);
    let probability = d
        .get("probability")
        .and_then(Value::as_f64)
        .unwrap_or(1.0)
        .max(0.01);
    let n = (per_gate * strength / total / probability).round().max(1.0) as i64;
    let mut kind = "CHROMIN_BOX_1".to_string();
    for row in d
        .get("box_thresholds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(at) = row.get(1).and_then(Value::as_i64)
            && n >= at
            && let Some(k) = row.get(0).and_then(Value::as_str)
        {
            kind = k.to_string();
        }
    }
    Some((kind, n))
}
