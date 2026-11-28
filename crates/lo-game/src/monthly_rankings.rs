//! Monthly Astral Ascension and Eternal Black Light rankings (`monthly_rankings.py`): the month's record, the Rank
//! tab's rows and the payout of a month that ended.

use crate::bundles::Msg;
use crate::rankings::Rankings;
use lo_save::Profile;
use serde_json::{Map, Value, json};

/// `MODES`: the ranking table, title prefix and name of each mode.
pub const MODES: [(&str, i64, &str, &str); 2] = [
    ("astral", 9, "title_astralRankings-", "Astral Ascension"),
    ("ebl", 7, "title_blacklightRankings-", "Eternal Black Light"),
];
pub const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// A ranking row: `(rank, name, value, is the player, the bot row's last change)`.
pub type Row = (i64, String, i64, bool, i64);

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// `month()`: the local `YYYY-MM`.
pub fn month(now: f64) -> String {
    lo_core::pytime::from_timestamp(now)
        .map(|t| t.format("%Y-%m").to_string())
        .unwrap_or_default()
}

/// `_entry`: the month's record in `d` (a new month keeps the old one as `prev`).
fn entry<'a>(d: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    let newer = d
        .get("month")
        .and_then(|m| m.get("key"))
        .and_then(Value::as_str)
        .is_some_and(|k| k > key);
    if newer {
        return d
            .get_mut("month")
            .and_then(Value::as_object_mut)
            .expect("month");
    }
    let same = d
        .get("month")
        .and_then(|m| m.get("key"))
        .and_then(Value::as_str)
        == Some(key);
    if !same {
        let prev = d
            .get("month")
            .cloned()
            .or_else(|| d.get("prev").cloned())
            .unwrap_or(Value::Null);
        d.insert("prev".into(), prev);
        d.insert("month".into(), json!({"key": key, "best": 0, "runs": []}));
    }
    d.get_mut("month")
        .and_then(Value::as_object_mut)
        .expect("month")
}

/// `record`: a finished run's result (Astral's best three runs count, Eternal Black Light the furthest wave).
pub fn record(p: &mut Profile, mode: &str, value: i64, now: f64) {
    let key = month(now);
    if p.d.get("monthly").and_then(Value::as_object).is_none() {
        p.d["monthly"] = json!({});
    }
    let d = p.d["monthly"]
        .as_object_mut()
        .expect("monthly")
        .entry(mode.to_string())
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("mode");
    let e = entry(d, &key);
    if mode == "astral" {
        let mut runs: Vec<i64> = e["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        runs.push(value);
        runs.sort_unstable_by(|a, b| b.cmp(a));
        runs.truncate(3);
        e.insert("best".into(), json!(runs.iter().sum::<i64>()));
        e.insert("runs".into(), json!(runs));
    } else {
        let best = e
            .get("best")
            .map_or(0, |v| v.as_f64().unwrap_or(0.0) as i64);
        e.insert("best".into(), json!(best.max(value)));
    }
    p.mark_dirty();
}

/// `record_bot`: a bot pilot's result in its mode's record (`MD.state(bot, mode)`), with the row's last change.
pub fn record_bot(d: &mut Map<String, Value>, mode: &str, reached: i64, now: f64) {
    let key = month(now);
    let e = entry(d, &key);
    let old = e
        .get("best")
        .map_or(0, |v| v.as_f64().unwrap_or(0.0) as i64);
    if mode == "astral" {
        let mut runs: Vec<i64> = e["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        runs.push(reached * 500);
        runs.sort_unstable_by(|a, b| b.cmp(a));
        runs.truncate(3);
        let best: i64 = runs.iter().sum();
        e.insert("runs".into(), json!(runs));
        e.insert("best".into(), json!(best));
    } else {
        e.insert("best".into(), json!(old.max(reached)));
    }
    if e.get("best")
        .map_or(0, |v| v.as_f64().unwrap_or(0.0) as i64)
        != old
    {
        e.insert("at".into(), json!((now * 1000.0) as i64));
    }
}

/// `_value`: the month's value in a record (`best` or another field).
fn value_of(d: &Value, key: &str, field: &str) -> i64 {
    for name in ["month", "prev"] {
        if let Some(e) = d.get(name)
            && e.get("key").and_then(Value::as_str) == Some(key)
        {
            return num(e.get(field)) as i64;
        }
    }
    0
}

/// `rows`: the month's ranking (the player and the bots with a result), best first.
pub fn rows(p: &Profile, mode: &str, key: Option<&str>, now: f64) -> Vec<Row> {
    let key = key.map(str::to_string).unwrap_or_else(|| month(now));
    let name = p.d["pilot"]
        .get("userName")
        .and_then(Value::as_str)
        .unwrap_or("");
    let d =
        p.d.get("monthly")
            .and_then(|m| m.get(mode))
            .cloned()
            .unwrap_or(json!({}));
    let mut out: Vec<Row> = vec![(0, name.to_string(), value_of(&d, &key, "best"), true, 0)];
    out.retain(|r| r.2 > 0);
    out.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    out.iter()
        .enumerate()
        .map(|(i, r)| (i as i64 + 1, r.1.clone(), r.2, r.3, r.4))
        .collect()
}

/// `table`: the top rows and the player's row (or the zero row).
pub fn table(
    p: &Profile,
    mode: &str,
    key: Option<&str>,
    count: usize,
    now: f64,
) -> (Vec<Row>, Row) {
    let r = rows(p, mode, key, now);
    let me = r.iter().find(|x| x.3).cloned().unwrap_or((
        0,
        p.d["pilot"]
            .get("userName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        0,
        true,
        0,
    ));
    (r.into_iter().take(count).collect(), me)
}

/// `title_for`: the month's set title, or the table's when the client has none.
pub fn title_for(ranks: &Rankings, mode: &str, key: &str, default: &str) -> String {
    let Some((_, _, prefix, _)) = MODES.iter().find(|(m, _, _, _)| *m == mode) else {
        return default.to_string();
    };
    let (y, m) = key.split_once('-').unwrap_or((key, "1"));
    let Some(month) = m
        .parse::<usize>()
        .ok()
        .and_then(|i| MONTHS.get(i.saturating_sub(1)))
    else {
        return default.to_string();
    };
    let t = format!("{prefix}{month}{y}set1");
    if ranks.titles.contains(&t) {
        t
    } else {
        default.to_string()
    }
}

/// `MonthlyRankings`: the monthly payout (a month that ended and was not paid yet).
#[derive(Default)]
pub struct MonthlyRankings {
    next: f64,
}

impl MonthlyRankings {
    pub fn new() -> MonthlyRankings {
        MonthlyRankings::default()
    }

    pub fn login_msgs(
        &self,
        p: &mut Profile,
        ranks: &Rankings,
        now: f64,
        reward: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        gain: &mut dyn FnMut(&mut Profile, &str, i64),
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        self.settle(p, ranks, now, reward, gain, log)
    }

    pub fn tick(
        &mut self,
        p: &mut Profile,
        ranks: &Rankings,
        now: f64,
        reward: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        gain: &mut dyn FnMut(&mut Profile, &str, i64),
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        if now < self.next {
            return Vec::new();
        }
        self.next = now + 60.0;
        self.settle(p, ranks, now, reward, gain, log)
    }

    /// `settle`: the ended month's rank, rewards and title.
    fn settle(
        &self,
        p: &mut Profile,
        ranks: &Rankings,
        now: f64,
        reward: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        gain: &mut dyn FnMut(&mut Profile, &str, i64),
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let mut msgs = Vec::new();
        let cur = month(now);
        for (mode, table_id, _, name) in MODES {
            let Some(d) = p.d.get("monthly").and_then(|m| m.get(mode)).cloned() else {
                continue;
            };
            let running = d
                .get("month")
                .and_then(|m| m.get("key"))
                .and_then(Value::as_str)
                != Some(cur.as_str());
            let e = if running {
                d.get("month").cloned()
            } else {
                d.get("prev").cloned()
            };
            let Some(e) = e.filter(|e| {
                let key = e.get("key").and_then(Value::as_str).unwrap_or("");
                !e.get("paid").is_some_and(lo_core::settings::truthy)
                    && key < cur.as_str()
                    && num(e.get("best")) != 0.0
            }) else {
                continue;
            };
            let key = e
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let rows = rows(p, mode, Some(&key), now);
            let rank = rows.iter().find(|x| x.3).map_or(0, |x| x.0);
            if let Some(e) =
                p.d["monthly"][mode][if running { "month" } else { "prev" }].as_object_mut()
            {
                e.insert("paid".into(), json!(true));
            }
            p.mark_dirty();
            let rng = ranks
                .tables
                .get(&table_id.to_string())
                .and_then(|t| t["ranges"].as_array())
                .into_iter()
                .flatten()
                .find(|r| num(r.get("from_")) <= rank as f64 && rank as f64 <= num(r.get("e")))
                .cloned();
            let Some(rng) = rng else {
                log(&format!(
                    "   monthly ranking {name} {key}: rank {rank}, no reward"
                ));
                continue;
            };
            for item in rng["items"].as_array().into_iter().flatten() {
                let Some(row) = item.as_array() else { continue };
                let loot = row.first().and_then(Value::as_str).unwrap_or("");
                let n = num(row.get(1)) as i64;
                if let Some(kind) = match loot {
                    "currency_uridium" => Some("uridium"),
                    "currency_credits" => Some("credits"),
                    "currency_honour" => Some("honor"),
                    "currency_experience" => Some("ep"),
                    _ => None,
                } {
                    gain(p, kind, n);
                } else {
                    msgs.extend(reward(p, loot, n));
                }
            }
            if let Some(title) = rng.get("title").and_then(Value::as_str) {
                let t = title_for(ranks, mode, &key, title);
                crate::ranks::grant_title(p, &t);
            }
            log(&format!(
                "   monthly ranking {name} {key}: rank {rank}, rewards paid"
            ));
        }
        msgs
    }
}
