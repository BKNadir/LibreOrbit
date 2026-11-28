//! Ranking rewards (OpenOrbit's `rankings.py`): `RankRewardRequest {ranking, rankType}` -> `RankRewardCommand` with the
//! range's rewards, from `data/ranking_rewards.json`. In single player only the player is ranked; the tables show in
//! the window.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_core::pytime;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

pub struct Rankings {
    /// rankType -> {ranges: [...]}.
    pub tables: Map<String, Value>,
    /// The titles that exist per set (`title_sets`).
    pub titles: HashSet<String>,
}

impl Rankings {
    pub fn load(data: &GameData) -> Result<Rankings, String> {
        let d = data
            .raw("ranking_rewards.json")
            .map_err(|e| format!("ranking_rewards.json: {e}"))?;
        let titles = d["title_sets"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| !k.starts_with('_'))
            .flat_map(|(_, v)| v.as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        Ok(Rankings {
            tables: d["tables"].as_object().cloned().unwrap_or_default(),
            titles,
        })
    }

    fn range_mod(r: &Value) -> Value {
        json!({"_": "RankRewardRangeModule", "from": r["from_"], "to": r["e"]})
    }

    /// `set_title`: the title of the set the month shows (`title_<ranking>-<month><year>set<n>`), else the table's.
    pub fn set_title(&self, key: &str, now: f64) -> String {
        let Some(pos) = key.rfind('-') else {
            return key.to_string();
        };
        let (base, seg) = (&key[..pos], &key[pos + 1..]);
        let b = seg.as_bytes();
        let shaped = base.starts_with("title_")
            && base.ends_with("Rankings")
            && b.len() == 12
            && b[..3].iter().all(u8::is_ascii_lowercase)
            && b[3..7].iter().all(u8::is_ascii_digit)
            && &b[7..10] == b"set"
            && b[10].is_ascii_digit()
            && b[11].is_ascii_digit();
        if !shaped {
            return key.to_string();
        }
        let Some(t) = pytime::localtime(now.floor() as i64) else {
            return key.to_string();
        };
        use chrono::Datelike;
        let (mut y, mut mo, day) = (t.at.year(), t.at.month(), t.at.day());
        let mut n = if day < 20 { 1 } else { 2 };
        if day <= 3 {
            if mo > 1 {
                mo -= 1;
                n = 2;
            } else {
                y -= 1;
                mo = 12;
                n = 2;
            }
        }
        let cand = format!("{base}-{}{}set{n}", MONTHS[(mo - 1) as usize], y);
        if self.titles.contains(&cand) {
            cand
        } else {
            key.to_string()
        }
    }

    fn items(&self, r: &Value, now: f64) -> Vec<Value> {
        let mut out: Vec<Value> = r["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| json!({"_": "RewardModule", "lootId": p[0], "amount": p[1]}))
            .collect();
        if let Some(title) = r.get("title").and_then(Value::as_str) {
            out.push(json!({"_": "RewardTitleModule", "titleKey": self.set_title(title, now)}));
        }
        out
    }

    /// `reward`: the command, an empty list when the ranking is outside the ranges, None when there is no table.
    pub fn reward(&self, f: &Value, now: f64) -> Option<Vec<Msg>> {
        let rank_type = f.get("rankType").and_then(Value::as_i64).unwrap_or(0);
        let t = self.tables.get(&rank_type.to_string())?;
        let n = f.get("ranking").and_then(Value::as_i64).unwrap_or(0);
        let r = t["ranges"].as_array().into_iter().flatten().find(|r| {
            let from = r["from_"].as_i64().unwrap_or(0);
            let e = r["e"].as_i64().unwrap_or(0);
            from <= n && n <= e
        });
        match r {
            None => Some(Vec::new()),
            Some(r) => Some(vec![(
                "RankRewardCommand".to_string(),
                json!({
                    "rankType": rank_type,
                    "rewardContentModuleList": self.items(r, now),
                    "rewardRange": Self::range_mod(r),
                }),
            )]),
        }
    }
}
