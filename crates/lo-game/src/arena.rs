//! Voyagers' Ascent and Trinity Trials entrances (`arena.py`), the refusal paths: an impossible difficulty answers the
//! mode's window and the "cannot enter" text.

use crate::bundles::Msg;
use crate::shop::Shop;
use chrono::Datelike;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Arena {
    /// `pve_modes.json`.
    d: Value,
}

impl Arena {
    pub fn load(data: &GameData) -> Result<Arena, String> {
        let d = data
            .raw("pve_modes.json")
            .map_err(|e| format!("pve_modes.json: {e}"))?;
        Ok(Arena { d })
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "VoyagersGateEnterRequest" | "TrinityTrialsGateEnterRequest"
        )
    }

    /// `Arena.portals`: the mode's portal in the company's X-1/X-8 (voyagers then trinity).
    pub fn portals(
        &self,
        links: &crate::map_links::MapLinks,
        p: &Profile,
        map_id: i64,
        station: Option<&Value>,
    ) -> Vec<Value> {
        use crate::extra_portals::{MAP_H, MAP_W};
        let fac = p.d["pilot"].get("factionId").and_then(Value::as_i64);
        let cls = links.map_class(map_id);
        if links.company(map_id) != fac {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (key, slot) in [("voyagers", 1i64), ("trinity", 2i64)] {
            let d = &self.d[key];
            let mut entry = d["entry"].as_array().into_iter().flatten();
            if !entry.any(|e| e.as_str() == Some(cls.as_str())) {
                continue;
            }
            let x = MAP_W / 2 + 200 - (2 - slot) * 1400;
            let mut y = 3000i64;
            if let Some(s) = station {
                let (sx, sy) = (
                    s["posX"].as_f64().unwrap_or(0.0),
                    s["posY"].as_f64().unwrap_or(0.0),
                );
                if (x as f64 - sx).hypot(y as f64 - sy) < 2500.0 {
                    y = MAP_H - y;
                }
            }
            out.push(json!({
                "gateId": 153_900_000 + slot, "x": x, "y": y, "target": 0,
                "designId": d["portal"], "gate": key, "windowed": key, "entry": cls,
            }));
        }
        out
    }

    fn today(now: f64) -> String {
        lo_core::pytime::localtime(now as i64)
            .map(|t| t.at.date().to_string())
            .unwrap_or_default()
    }

    fn ensure(&self, p: &mut Profile, key: &str, now: f64) {
        let day = Self::today(now);
        let d = p.d.as_object_mut().expect("profile");
        let pve = d
            .entry("pve")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("pve");
        let s = pve
            .entry(key.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("arena");
        if s.get("day").and_then(Value::as_str) != Some(day.as_str()) {
            s.insert("day".into(), json!(day));
            s.insert("entries".into(), json!({}));
        }
        s.entry("entries").or_insert_with(|| json!({}));
        p.mark_dirty();
    }

    fn vip(&self, p: &Profile, key: &str) -> bool {
        let item = self.d[key]["vip"].as_str().unwrap_or("");
        p.resource(item) > 0.0
    }

    fn free_max(&self, p: &Profile, key: &str) -> i64 {
        let f = self.d[key]["free"].as_i64().unwrap_or(0);
        let extra = if self.vip(p, key) {
            self.d[key]["vip_extra"].as_i64().unwrap_or(0)
        } else {
            0
        };
        f + extra
    }

    fn free_left(&self, p: &mut Profile, key: &str, now: f64) -> i64 {
        let max = self.free_max(p, key);
        self.ensure(p, key, now);
        let bonus = p.d["pve"][key]
            .get("bonus")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        max + bonus
    }

    fn tokens(&self, p: &Profile, key: &str) -> i64 {
        let item = self.d[key]["token"].as_str().unwrap_or("");
        p.resource(item) as i64
    }

    fn loot_prob(loot: &str, a: &Value) -> Value {
        let (lo, hi) = a
            .as_array()
            .map(|r| {
                (
                    r.first().and_then(Value::as_i64).unwrap_or(0),
                    r.get(1).and_then(Value::as_i64).unwrap_or(0),
                )
            })
            .unwrap_or_else(|| {
                let n = a.as_i64().unwrap_or(0);
                (n, n)
            });
        json!({"_": "LootProbabilityModule", "lootId": loot, "minLootAmount": lo,
               "maxLootAmount": hi, "probabilityPercentage": 100.0})
    }

    fn voyagers_window(&self, p: &mut Profile, now: f64) -> Msg {
        self.ensure(p, "voyagers", now);
        let on = p.d["pve"]["voyagers"]
            .get("on")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let diffs = self.d["voyagers"]["difficulties"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let opened = on.clamp(1, diffs.len() as i64);
        let star = self.d["voyagers"]["star_sec"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let secs = |i: usize| star.get(i).and_then(Value::as_i64).unwrap_or(0);
        let stars: Vec<Value> = diffs
            .iter()
            .enumerate()
            .map(|(i, z)| {
                let rows = |star: &str| -> Vec<Value> {
                    z["rewards"][star]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| {
                            let l = r.as_array()?.first()?.as_str()?;
                            Some(Self::loot_prob(l, r.get(1).unwrap_or(&Value::Null)))
                        })
                        .collect()
                };
                json!({
                    "_": "VoyagersGateStarRewardCommand",
                    "instanceLevel": i as i64 + 1,
                    "star1Loots": rows("1"),
                    "star2Loots": rows("2"),
                    "star3Loots": rows("3"),
                })
            })
            .collect();
        let bonus = p.d["pve"]["voyagers"]
            .get("bonus")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        (
            "VoyagersGateWindowCommand".to_string(),
            json!({
                "maxOpenLevel": opened,
                "Star1Seconds": secs(2),
                "Star2Seconds": secs(1),
                "Star3Seconds": secs(0),
                "curLootAmount": self.tokens(p, "voyagers"),
                "lootId": self.d["voyagers"]["token"],
                "maxFreeNum": self.free_max(p, "voyagers") + bonus,
                "freeChallengedNum": 0,
                "starRewardLoots": stars,
            }),
        )
    }

    fn arenas_today(&self, now: f64) -> Vec<i64> {
        let Some(t) = lo_core::pytime::localtime(now as i64) else {
            return Vec::new();
        };
        let wd = t.at.date().weekday().num_days_from_monday() as i64;
        let mut out: Vec<i64> = self.d["trinity"]["days"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, days)| {
                days.as_array()
                    .into_iter()
                    .flatten()
                    .any(|d| d.as_i64() == Some(wd))
            })
            .filter_map(|(k, _)| k.parse().ok())
            .collect();
        out.sort_unstable();
        out
    }

    fn trinity_opened(&self, os_level: i64) -> i64 {
        self.d["trinity"]["difficulties"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, z)| os_level >= z["os_level"].as_i64().unwrap_or(1))
            .map(|(i, _)| i as i64 + 1)
            .max()
            .unwrap_or(1)
    }

    fn trinity_window(&self, p: &mut Profile, now: f64) -> Msg {
        let today = self.arenas_today(now);
        let free = self.free_left(p, "trinity", now) > 0;
        let opened = self.trinity_opened(1);
        (
            "TrinityTrialsGateWindowCommand".to_string(),
            json!({
                "isFree": free,
                "curLootAmount": self.tokens(p, "trinity"),
                "lootId": self.d["trinity"]["token"],
                "attributeType": today.first().copied().unwrap_or(1),
                "openDifficulty": opened,
                "openAttributes": today.iter().map(|a| json!({
                    "_": "TupleTwoModule", "param0": a.to_string(),
                    "param1": if free { "1" } else { "0" },
                })).collect::<Vec<_>>(),
            }),
        )
    }

    pub fn handle(
        &self,
        name: &str,
        shop: &Shop,
        p: &mut Profile,
        f: &Value,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let _ = shop;
        if name == "VoyagersGateEnterRequest" {
            let lvl = f.get("instanceLevel").and_then(Value::as_i64).unwrap_or(1);
            let free = f.get("isFree").is_some_and(lo_core::settings::truthy);
            self.ensure(p, "voyagers", now);
            let on = p.d["pve"]["voyagers"]
                .get("on")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let diffs = self.d["voyagers"]["difficulties"]
                .as_array()
                .map_or(0, Vec::len) as i64;
            let opened = on.clamp(1, diffs);
            let can = if free {
                self.free_left(p, "voyagers", now) > 0
            } else {
                self.tokens(p, "voyagers") > 0
            };
            if !(1..=opened).contains(&lvl) || !can {
                log(&format!(
                    "   Voyagers: cannot enter (difficulty {lvl} / {opened}, {})",
                    if free { "free" } else { "token" }
                ));
                return vec![
                    self.voyagers_window(p, now),
                    Shop::screen("You cannot enter this difficulty right now."),
                ];
            }
            return Vec::new();
        }
        let attr = f.get("attributeType").and_then(Value::as_i64).unwrap_or(1);
        let lvl = f.get("difficulty").and_then(Value::as_i64).unwrap_or(1);
        let today = self.arenas_today(now);
        let free = self.free_left(p, "trinity", now) > 0;
        let os_level =
            p.d.get("pve")
                .and_then(|e| e.get("trinity_os"))
                .and_then(|o| o.get("level"))
                .and_then(Value::as_i64)
                .unwrap_or(1);
        let opened = self.trinity_opened(os_level);
        let can = if free {
            self.free_left(p, "trinity", now) > 0
        } else {
            self.tokens(p, "trinity") > 0
        };
        if !today.contains(&attr) || !(1..=opened).contains(&lvl) || !can {
            log(&format!(
                "   Trinity: cannot enter (arena {attr} today {today:?}, difficulty {lvl} / {opened})"
            ));
            return vec![
                self.trinity_window(p, now),
                Shop::screen("This arena or difficulty is not available right now."),
            ];
        }
        Vec::new()
    }
}
