//! `reward_renewal.py`: the deterministic renewal of the Monthly Deluxe and Bonus Calendar (Mini Client) lists.
//!
//! The unit values come from the twelve real daily-login lists (`daily_login.json`); the Monthly Deluxe keeps its
//! recorded shape in the recorded month and takes other real items of the same kind in later months; the Bonus
//! Calendar keeps the recorded Trial of Terrors list for Halloween and rewrites an event's list from it, with the
//! event's currency in place of the Halloween currency. Every choice uses `random.Random(zlib.crc32(repr(key)))`,
//! so the same month or event year always gives the same list.

use lo_core::GameData;
use lo_core::pyrandom::Random;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The recorded lists' year (`BASE_YEAR`) and the recorded Monthly Deluxe's month (`DELUXE_BASE`).
const BASE_YEAR: i64 = 2026;
const DELUXE_BASE: &str = "2026-11";
const HALLOWEEN: [&str; 2] = [
    "resource_collectable_candy-corn",
    "resource_collectable_golden-candy-corn",
];
/// Median drop per occurrence in the event data (`EVENT_CURRENCY_DROP`).
const EVENT_CURRENCY_DROP: [(&str, f64); 5] = [
    ("resource_collectable_candy-corn", 113.0),
    ("resource_collectable_golden-candy-corn", 2.0),
    ("resource_collectable_chaos-fragment", 56.0),
    ("resource_collectable_pulse-core", 8.0),
    ("resource_collectable_byte-remnant", 17.5),
];

/// A row of the recorded lists: `[lootId, count, special]`.
type Row = (String, i64, bool);

pub struct RewardRenewal {
    mini_client: Vec<Row>,
    monthly_deluxe: Vec<(String, i64)>,
    value: BTreeMap<String, f64>,
    special: f64,
    finals: Vec<String>,
    deluxe_day: f64,
    mini_day: f64,
    pool: Vec<String>,
}

/// Python's `statistics.median` (the mean of the two middle values for an even count).
fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

/// `kind`: the reward's class from its lootId's prefix.
fn kind(loot: &str) -> &'static str {
    for (pre, k) in [
        ("booster_", "booster"),
        ("ammunition_laser_", "laser"),
        ("ammunition_rocket", "rocket"),
        ("ammunition_mine", "mine"),
        ("ammunition_", "special"),
        ("resource_extra-energy", "energy"),
        ("currency_", "currency"),
        ("equipment_", "equipment"),
        ("pet_designs", "design"),
        ("drone_designs", "design"),
        ("ship_", "design"),
    ] {
        if loot.starts_with(pre) {
            return k;
        }
    }
    "resource"
}

/// `nice`: two significant digits, at least 1.
fn nice(n: f64) -> i64 {
    if n < 1.0 {
        return 1;
    }
    let p = 10f64.powi(((n.log10() as i32) - 1).max(0));
    ((n / p).round_ties_even() * p) as i64
}

/// A part of the `repr` of `_rng`'s key tuple.
enum Part<'a> {
    Str(&'a str),
    Int(i64),
}

/// Python's `repr` of a string (single quotes unless it holds one).
fn repr_str(s: &str) -> String {
    let esc = s.replace('\\', "\\\\").replace('\'', "\\'");
    if s.contains('\'') && !s.contains('"') {
        format!("\"{s}\"")
    } else {
        format!("'{esc}'")
    }
}

fn rows(v: &Value) -> Vec<Row> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let a = r.as_array()?;
            Some((
                a.first()?.as_str()?.to_string(),
                a.get(1)?.as_i64()?,
                a.get(2).is_some_and(lo_core::settings::truthy),
            ))
        })
        .collect()
}

impl RewardRenewal {
    pub fn load(data: &GameData) -> Result<RewardRenewal, String> {
        let login = data
            .raw("daily_login.json")
            .map_err(|e| format!("daily_login.json: {e}"))?;
        let tickets = data
            .raw("tickets.json")
            .map_err(|e| format!("tickets.json: {e}"))?;
        let mini_client = rows(&tickets["mini_client"]);
        let monthly_deluxe: Vec<(String, i64)> = tickets["monthly_deluxe"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let a = r.as_array()?;
                Some((a.first()?.as_str()?.to_string(), a.get(1)?.as_i64()?))
            })
            .collect();
        // `_values`: an ordinary day of the real login calendars is 1
        let mut normal: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut special: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut last_days: Vec<Value> = Vec::new();
        for days in login["months"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, v)| v)
        {
            let arr = days.as_array().cloned().unwrap_or_default();
            if let Some(last) = arr.last() {
                last_days.push(last.clone());
            }
            for r in arr.iter().take(arr.len().saturating_sub(1)) {
                let Some(item) = r["item"].as_str() else {
                    continue;
                };
                let count = r["count"].as_f64().unwrap_or(0.0);
                if r.get("special").is_some_and(lo_core::settings::truthy) {
                    special.entry(item.to_string()).or_default().push(count);
                } else {
                    normal.entry(item.to_string()).or_default().push(count);
                }
            }
        }
        let ratios: Vec<f64> = special
            .iter()
            .filter(|(i, _)| normal.contains_key(*i))
            .map(|(i, a)| median(a) / median(&normal[i]))
            .collect();
        let sp = if ratios.is_empty() {
            3.0
        } else {
            median(&ratios)
        };
        let mut value: BTreeMap<String, f64> = normal
            .iter()
            .map(|(i, a)| (i.clone(), 1.0 / median(a)))
            .collect();
        for (i, a) in &special {
            value.entry(i.clone()).or_insert_with(|| sp / median(a));
        }
        let cc = 1.0 / 10000.0;
        for (c, drop_) in EVENT_CURRENCY_DROP {
            value
                .entry(c.to_string())
                .or_insert(cc * EVENT_CURRENCY_DROP[0].1 / drop_);
        }
        for (l, n, sp_day) in &mini_client {
            value
                .entry(l.clone())
                .or_insert_with(|| if *sp_day { sp } else { 1.0 } / *n as f64);
        }
        for (l, n) in &monthly_deluxe {
            value.entry(l.clone()).or_insert(1.0 / *n as f64);
        }
        // `FINALS`: the last-day equipment of the real calendars and the recorded Monthly Deluxe
        let mut finals: BTreeSet<String> = BTreeSet::new();
        for last in &last_days {
            if let Some(item) = last["item"].as_str() {
                if kind(item) == "equipment" {
                    finals.insert(item.to_string());
                }
            }
            if let Some(p) = last.get("premium").filter(|p| p.is_object()) {
                if let Some(item) = p["item"].as_str() {
                    if kind(item) == "equipment" {
                        finals.insert(item.to_string());
                    }
                }
            }
        }
        if let Some((l, _)) = monthly_deluxe.last() {
            finals.insert(l.clone());
        }
        let scale = |rows: &[Row], value: &BTreeMap<String, f64>| {
            let r: Vec<f64> = rows
                .iter()
                .filter(|(l, _, _)| {
                    value.contains_key(l)
                        && !matches!(kind(l), "currency" | "equipment" | "booster")
                        && !HALLOWEEN.contains(&l.as_str())
                })
                .map(|(l, n, _)| *n as f64 * value[l])
                .collect();
            if r.is_empty() { 1.0 } else { median(&r) }
        };
        let deluxe_rows: Vec<Row> = monthly_deluxe
            .iter()
            .map(|(l, n)| (l.clone(), *n, false))
            .collect();
        let deluxe_day = scale(&deluxe_rows, &value);
        let mini_day = scale(&mini_client, &value);
        // `POOL`: the generic real rewards of the login calendars
        let mut pool: BTreeSet<String> = BTreeSet::new();
        for days in login["months"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, v)| v)
        {
            let arr = days.as_array().cloned().unwrap_or_default();
            for r in arr.iter().take(arr.len().saturating_sub(1)) {
                if let Some(item) = r["item"].as_str() {
                    if matches!(
                        kind(item),
                        "booster" | "laser" | "rocket" | "mine" | "energy" | "resource"
                    ) && !HALLOWEEN.contains(&item)
                    {
                        pool.insert(item.to_string());
                    }
                }
            }
        }
        Ok(RewardRenewal {
            mini_client,
            monthly_deluxe,
            value,
            special: sp,
            finals: finals.into_iter().collect(),
            deluxe_day,
            mini_day,
            pool: pool.into_iter().collect(),
        })
    }

    fn rng(parts: &[Part]) -> Random {
        let inner: Vec<String> = parts
            .iter()
            .map(|p| match p {
                Part::Str(s) => repr_str(s),
                Part::Int(i) => i.to_string(),
            })
            .collect();
        let repr = if inner.len() == 1 {
            format!("({},)", inner[0])
        } else {
            format!("({})", inner.join(", "))
        };
        Random::new(i64::from(lo_save::mutate::pycrc::crc32(repr.as_bytes())))
    }

    fn swap(
        &self,
        rng: &mut Random,
        loot: &str,
        n: i64,
        day: f64,
        used: &HashSet<String>,
        any_kind: bool,
    ) -> (String, i64) {
        let k = kind(loot);
        let cands: Vec<&String> = self
            .pool
            .iter()
            .filter(|i| {
                ((any_kind && kind(i) != "booster") || kind(i) == k)
                    && i.as_str() != loot
                    && !used.contains(*i)
            })
            .collect();
        // Python's `[...] or [loot]`: the fallback list is still chosen, consuming a draw
        let fallback = [loot.to_string()];
        let new = if cands.is_empty() {
            rng.choice(&fallback).to_string()
        } else {
            rng.choice(&cands).to_string()
        };
        if k == "booster" && !any_kind {
            return (new, n);
        }
        let v = self.value.get(&new).copied().unwrap_or(1.0);
        (new, nice(day / v))
    }

    /// `deluxe_list(month_key)`: the 28 days of a subscription that started in that month (`[[lootId, count]]`).
    pub fn deluxe_list(&self, month_key: &str) -> Vec<Value> {
        if month_key == DELUXE_BASE {
            return self
                .monthly_deluxe
                .iter()
                .map(|(l, n)| json!([l, n]))
                .collect();
        }
        let mut rng = Self::rng(&[Part::Str("deluxe"), Part::Str(month_key)]);
        let mut out = Vec::new();
        let mut used: HashSet<String> = HashSet::new();
        let last = self.monthly_deluxe.len().saturating_sub(1);
        for (i, (loot, n)) in self.monthly_deluxe.iter().enumerate() {
            if i == last {
                out.push(json!([rng.choice(&self.finals), 1]));
            } else if kind(loot) == "currency" {
                out.push(json!([loot, n]));
            } else {
                let (new, m) = self.swap(&mut rng, loot, *n, self.deluxe_day, &used, false);
                used.insert(new.clone());
                out.push(json!([new, m]));
            }
        }
        out
    }

    /// `mini_list(event, year, own, currency)`: the Bonus Calendar of an event's run (`[[lootId, count, special]]`).
    /// `own`: the event's real list and its year.
    pub fn mini_list(
        &self,
        event: &str,
        year: i64,
        own: Option<(&[Value], i64)>,
        currency: &[String],
    ) -> Vec<Value> {
        let (real, real_year) = match own {
            Some((list, y)) => (rows(&Value::Array(list.to_vec())), Some(y)),
            None => (self.mini_client.clone(), None),
        };
        if own.is_some() && real_year == Some(year) {
            return real.iter().map(|(l, n, s)| json!([l, n, s])).collect();
        }
        if own.is_none() && event == "halloween" && year == BASE_YEAR {
            return real.iter().map(|(l, n, s)| json!([l, n, s])).collect();
        }
        let mut rng = Self::rng(&[Part::Str("mini"), Part::Str(event), Part::Int(year)]);
        let cur: Vec<&str> = currency
            .iter()
            .map(String::as_str)
            .filter(|c| self.value.contains_key(*c))
            .collect();
        let mut out = Vec::new();
        let mut used: HashSet<String> = HashSet::new();
        for (loot, n, sp) in real {
            let day = self.mini_day * if sp { self.special } else { 1.0 };
            let hall = HALLOWEEN.contains(&loot.as_str());
            if hall && event != "halloween" {
                if !cur.is_empty() {
                    let idx = HALLOWEEN
                        .iter()
                        .position(|h| *h == loot)
                        .unwrap_or(0)
                        .min(cur.len() - 1);
                    let c = cur[idx];
                    let amount = nice(
                        n as f64 * self.value.get(&loot).copied().unwrap_or(1.0)
                            / self.value.get(c).copied().unwrap_or(1.0),
                    );
                    out.push(json!([c, amount, sp]));
                    continue;
                }
                let (new, m) = self.swap(&mut rng, &loot, n, day, &used, true);
                used.insert(new.clone());
                out.push(json!([new, m, sp]));
                continue;
            }
            if hall {
                out.push(json!([loot, n, sp]));
                continue;
            }
            let (new, m) = self.swap(&mut rng, &loot, n, day, &used, false);
            used.insert(new.clone());
            out.push(json!([new, m, sp]));
        }
        out
    }
}
