//! Vortex of Greed (`vortex.py`), the window and its exchange shop: the Strike and Exit info command and the shop's
//! item list. The runs on the map and the purchases come next.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use chrono::Datelike;
use lo_core::settings::Settings;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

const SESSION_WINDOW: i64 = 15 * 60;

pub struct Vortex {
    /// `major_content.json`'s `vortex`.
    d: Value,
}

impl Vortex {
    pub fn load(data: &GameData) -> Result<Vortex, String> {
        let d = data
            .raw("major_content.json")
            .map_err(|e| format!("major_content.json: {e}"))?["vortex"]
            .clone();
        Ok(Vortex { d })
    }

    fn event(&self) -> &str {
        self.d["event"].as_str().unwrap_or("vortex_of_greed")
    }

    /// `vortex.active`: the Trial of Terrors window is open.
    pub fn active(&self, cal: &EventCalendar, now: f64) -> bool {
        cal.active(now).contains(self.event())
    }

    /// `Vortex.portals`: the windowed X-1 portal while the event runs.
    pub fn portals(
        &self,
        links: &crate::map_links::MapLinks,
        cal: &EventCalendar,
        p: &Profile,
        map_id: i64,
        station: Option<&Value>,
        now: f64,
    ) -> Vec<Value> {
        let Some(station) = station else {
            return Vec::new();
        };
        let fac = p.d["pilot"].get("factionId").and_then(Value::as_i64);
        if !self.active(cal, now)
            || links.map_class(map_id) != self.d["entry"].as_str().unwrap_or("X-1")
            || links.company(map_id) != fac
        {
            return Vec::new();
        }
        let (sx, sy) = (
            station["posX"].as_f64().unwrap_or(0.0),
            station["posY"].as_f64().unwrap_or(0.0),
        );
        let (cx, cy) = (
            (crate::extra_portals::MAP_W / 2) as f64,
            (crate::extra_portals::MAP_H / 2) as f64,
        );
        let x = (sx + (cx - sx) * 0.45) as i64;
        let y = (sy + (cy - sy) * 0.45 - 900.0) as i64;
        vec![json!({
            "gateId": 151_900_092, "x": x, "y": y, "target": 0,
            "designId": self.d["portal_design"].as_i64().unwrap_or(1),
            "windowed": "vortex",
            "tooltip": self.d["tooltip"].as_str().unwrap_or("ttip_jumpgate_sae"),
        })]
    }

    /// `session`: (open, start, end, double, next start).
    fn session(
        &self,
        settings: &Settings,
        now: f64,
    ) -> (bool, Option<f64>, Option<f64>, bool, f64) {
        let sec = self.d["session_sec"].as_f64().unwrap_or(900.0);
        if settings.switch("session_always_open") {
            let start = now - now.rem_euclid(SESSION_WINDOW as f64);
            return (
                true,
                Some(start),
                Some(start + sec),
                false,
                start + SESSION_WINDOW as f64,
            );
        }
        let Some(tm) = lo_core::pytime::localtime(now as i64) else {
            return (false, None, None, false, now + 86400.0);
        };
        let day = tm.at.date();
        let times: Vec<(i64, i64)> = self.d["sessions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let s = s.as_str()?;
                let (h, m) = s.split_once(':')?;
                Some((h.parse().ok()?, m.parse().ok()?))
            })
            .collect();
        let mut starts: Vec<(f64, i64, i64)> = Vec::new();
        for delta in [-1i64, 0, 1] {
            let d = day + chrono::Duration::days(delta);
            for (h, m) in &times {
                let dt = d.and_hms_opt(*h as u32, *m as u32, 0).unwrap_or_default();
                starts.push((lo_core::pytime::timestamp(dt), *h, *m));
            }
        }
        starts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let double_days: Vec<i64> = self.d["double_days"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        let double_hour = self.d["double_hour"].as_str().unwrap_or("");
        for (a, h, m) in &starts {
            if *a <= now && now < a + sec {
                let double = lo_core::pytime::localtime(*a as i64)
                    .map(|t| t.at.date().weekday().number_from_monday() as i64)
                    .is_some_and(|wd| double_days.contains(&wd))
                    && format!("{h:02}:{m:02}") == double_hour;
                let next = starts
                    .iter()
                    .find(|(x, _, _)| *x > *a)
                    .map(|(x, _, _)| *x)
                    .unwrap_or(a + 86400.0);
                return (true, Some(*a), Some(a + sec), double, next);
            }
        }
        let next = starts
            .iter()
            .find(|(x, _, _)| *x > now)
            .map(|(x, _, _)| *x)
            .unwrap_or(now + 86400.0);
        (false, None, None, false, next)
    }

    fn week_key(now: f64) -> String {
        lo_core::pytime::localtime(now as i64)
            .map(|t| {
                let iso = t.at.date().iso_week();
                format!("{}-W{:02}", iso.year(), iso.week())
            })
            .unwrap_or_default()
    }

    fn ensure(&self, p: &mut Profile, now: f64) {
        let week = Self::week_key(now);
        let d = p.d.as_object_mut().expect("profile");
        let st = d
            .entry("vortex")
            .or_insert_with(|| json!({"week": week, "earnings": 0, "claimed": {}}))
            .as_object_mut()
            .expect("vortex");
        if st.get("week").and_then(Value::as_str) != Some(week.as_str()) {
            st.insert("week".into(), json!(week));
            st.insert("earnings".into(), json!(0));
        }
        st.entry("earnings").or_insert(json!(0));
        st.entry("claimed").or_insert_with(|| json!({}));
        p.mark_dirty();
    }

    fn vip(&self, p: &Profile) -> bool {
        let item = self.d["vip_item"].as_str().unwrap_or("");
        p.resource(item) > 0.0
    }

    fn limit(&self, p: &Profile) -> i64 {
        if self.vip(p) {
            self.d["vip_limit"].as_i64().unwrap_or(0)
        } else {
            self.d["weekly_limit"].as_i64().unwrap_or(0)
        }
    }

    /// `info_cmd`: `StrikeAndExitInfoCommand`.
    pub fn info_cmd(
        &self,
        settings: &Settings,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
    ) -> Msg {
        self.ensure(p, now);
        let earnings = p.d["vortex"]
            .get("earnings")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let (open, _, _, double, nxt) = self.session(settings, now);
        let active = cal.is_active(self.event(), now);
        (
            "StrikeAndExitInfoCommand".to_string(),
            json!({
                "currentGetStellarCoin": earnings,
                "vip": self.vip(p),
                "nextOpenSeconds": if open { 0 } else { (nxt - now).max(0.0) as i64 },
                "inDouble": open && double,
                "StellarCoinLimit": self.limit(p),
                "inSession": open && active,
            }),
        )
    }

    fn period_key(&self, kind: i64, cal: &EventCalendar, now: f64) -> String {
        let t = lo_core::pytime::localtime(now as i64);
        let date = t.as_ref().map(|x| x.at.date());
        match kind {
            1 => date.map(|d| d.to_string()).unwrap_or_default(),
            2 => Self::week_key(now),
            3 => date
                .map(|d| d.format("%Y-%m").to_string())
                .unwrap_or_default(),
            4 => cal
                .period(self.event(), now)
                .map(|p| (p.0 as i64).to_string())
                .unwrap_or_else(|| "0".to_string()),
            _ => "always".to_string(),
        }
    }

    /// `shop_cmd`: `ExchangeShopCommand` for one of the shop's events.
    pub fn shop_cmd(
        &self,
        event: &str,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
    ) -> Option<Msg> {
        let sh = self.d["store"].get(event)?;
        self.ensure(p, now);
        let bought = p.d["vortex"]["claimed"]
            .get(event)
            .and_then(Value::as_object);
        let rows: Vec<Value> = sh["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|it| {
                let eid = it["eid"].as_i64().unwrap_or(0);
                let (per, n) = bought
                    .and_then(|b| b.get(&eid.to_string()))
                    .and_then(Value::as_array)
                    .map(|a| {
                        (
                            a.first().and_then(Value::as_str).unwrap_or("").to_string(),
                            a.get(1).and_then(Value::as_i64).unwrap_or(0),
                        )
                    })
                    .unwrap_or((String::new(), 0));
                let used =
                    if per == self.period_key(it["limit_type"].as_i64().unwrap_or(0), cal, now) {
                        n
                    } else {
                        0
                    };
                json!({
                    "_": "ExchangesShopItem",
                    "isSpecial": false,
                    "costs": [{"_": "RewardModule",
                               "lootId": self.d["currency"].as_str().unwrap_or(""),
                               "amount": it["price"]}],
                    "limitType": it["limit_type"],
                    "reward": {"_": "RewardModule", "lootId": it["reward"], "amount": it["count"]},
                    "maxLimit": it["cap"],
                    "limit": used,
                    "eid": eid,
                })
            })
            .collect();
        let vip = self.vip(p);
        let left = if cal.is_active(self.event(), now) {
            cal.time_left(self.event(), now)
        } else {
            0
        };
        let coin = self.d["currency"].as_str().unwrap_or("");
        Some((
            "ExchangeShopCommand".to_string(),
            json!({
                "items": rows,
                "assets": [{
                    "_": "InventoryItemModule", "upgradeLevel": 0, "lootId": coin,
                    "amount": p.resource(coin) as i64, "itemId": 0, "star": 0,
                    "isNew": false, "hangarId": 0, "extAttributes": [],
                    "inventoryItemAttributes": [],
                }],
                "isVIPShop": sh["vip"],
                "vipEndSeconds": if vip { left.max(0) } else { 0 },
                "isVIP": vip,
                "shopId": sh["store_id"],
                "eventName": event,
            }),
        ))
    }

    /// `handle`: the info and the shop's list (purchases are not ported yet).
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        settings: &Settings,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
    ) -> Option<Vec<Msg>> {
        if name == "StrikeAndExitInfoRequest" {
            return Some(vec![self.info_cmd(settings, cal, p, now)]);
        }
        if name == "ExchangeShopRequest" {
            let ev = f.get("eventName").and_then(Value::as_str).unwrap_or("");
            if self.d["store"].get(ev).is_none() {
                return Some(Vec::new());
            }
            if f.get("action").and_then(Value::as_i64).unwrap_or(0) != 0 {
                return None;
            }
            return self.shop_cmd(ev, cal, p, now).map(|m| vec![m]);
        }
        None
    }
}
