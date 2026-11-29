//! Daily reward windows (`daily_rewards.py`): the Mini Client (Bonus Calendar) reward, Monthly Deluxe and the Unity
//! client reward quests, their login messages and their claims. The lists come from `reward_renewal`; the quest
//! definitions' condition states from `quest_tracker.with_state` (the profile's values).

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::quest;
use crate::reward_renewal::RewardRenewal;
use lo_core::pytime;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

/// The shop item of the Monthly Deluxe and the recorded lists' year.
const DELUXE_ITEM: &str = "resource_monthly-deluxe";
const BASE_YEAR: i64 = 2026;

pub struct DailyRewards {
    /// `tickets.json` (the recorded lists and the Unity quests).
    d: Value,
    rr: RewardRenewal,
}

fn today(now: f64) -> chrono::NaiveDate {
    pytime::from_timestamp(now)
        .map(|t| t.date())
        .unwrap_or(chrono::NaiveDate::MIN)
}

fn iso(d: chrono::NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect()
}

impl DailyRewards {
    pub fn load(data: &GameData) -> Result<DailyRewards, String> {
        let d = data
            .raw("tickets.json")
            .map_err(|e| format!("tickets.json: {e}"))?;
        Ok(DailyRewards {
            rr: RewardRenewal::load(data)?,
            d,
        })
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "MiniClientRewardClaimRequest"
                | "MonthlyDeluxeClaimRequest"
                | "ClaimUnityClientRewardRequest"
        )
    }

    // ------------------------------------------------------------ Mini Client
    /// `mini_event`: the open event of type `MiniClientReward`, its period's id (`thanksgiving-2026`) and currencies.
    fn mini_event(&self, cal: &EventCalendar, now: f64) -> Option<(String, String, Vec<String>)> {
        for k in cal.active(now) {
            let Some(e) = cal.event(&k) else { continue };
            if !e.kinds().iter().any(|x| x == "MiniClientReward") {
                continue;
            }
            let pid = match cal.period(&k, now) {
                Some((a, _)) => pytime::from_timestamp(a)
                    .map(|d| format!("{k}-{}", d.format("%Y")))
                    .unwrap_or_else(|| k.clone()),
                None => k.clone(),
            };
            let currency = e
                .data
                .get("currency")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            return Some((k, pid, currency));
        }
        None
    }

    /// `mini_list(now)`: the running event's list (its own recorded one, or renewed by `reward_renewal`).
    fn mini_list(&self, cal: &EventCalendar, now: f64) -> Option<Vec<Value>> {
        let (event, pid, currency) = self.mini_event(cal, now)?;
        let key_year = pid
            .rsplit_once('-')
            .map(|(_, y)| y)
            .filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
            .and_then(|y| y.parse::<i64>().ok())
            .unwrap_or(BASE_YEAR);
        let own = self.d["mini_client_event"]
            .get(&event)
            .and_then(Value::as_array);
        Some(self.rr.mini_list(
            &event,
            key_year,
            own.map(|a| (a.as_slice(), BASE_YEAR)),
            &currency,
        ))
    }

    /// `mini_state`: the profile's record of the running period (cleared when the period changes).
    fn mini_state(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Option<String> {
        let (_, pid, _) = self.mini_event(cal, now)?;
        if p.d.get("mini_client").is_none() {
            p.d["mini_client"] = json!({});
        }
        if p.d["mini_client"].get("period").and_then(Value::as_str) != Some(pid.as_str()) {
            p.d["mini_client"] = json!({"period": pid, "day": Value::Null, "n": 0});
            p.mark_dirty();
        }
        Some(pid)
    }

    fn mini_info(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Option<Msg> {
        let (event, _, _) = self.mini_event(cal, now)?;
        let list = self.mini_list(cal, now)?;
        self.mini_state(cal, p, now)?;
        let n = p.d["mini_client"]["n"].as_i64().unwrap_or(0);
        let day = p.d["mini_client"]["day"].as_str().unwrap_or("");
        let claimable = n < list.len() as i64 && day != iso(today(now));
        let rows: Vec<Value> = list
            .iter()
            .filter_map(|r| {
                let a = r.as_array()?;
                Some(json!({"_": "MiniClientItemRewardModule",
                             "amount": a.get(1)?.as_i64()?,
                             "special": a.get(2).is_some_and(lo_core::settings::truthy),
                             "lootId": a.first()?.as_str()?}))
            })
            .collect();
        Some((
            "MiniClientRewardInfoCommand".to_string(),
            json!({"rewardList": rows, "isClaimable": claimable,
                   "timeToEndEvent": cal.time_left(&event, now), "daysClaimed": n}),
        ))
    }

    fn mini_claim(
        &self,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let day_info = |n: i64| {
            (
                "MiniClientRewardDayInfoCommand".to_string(),
                json!({"isClaimable": false, "daysClaimed": n}),
            )
        };
        let list = match self.mini_list(cal, now) {
            Some(l) => l,
            None => return vec![day_info(0)],
        };
        if self.mini_state(cal, p, now).is_none() {
            return vec![day_info(0)];
        }
        let n = p.d["mini_client"]["n"].as_i64().unwrap_or(0);
        let day = p.d["mini_client"]["day"].as_str().unwrap_or("");
        if n >= list.len() as i64 || day == iso(today(now)) {
            return vec![day_info(n)];
        }
        let Some(row) = list.get(n as usize).and_then(Value::as_array) else {
            return vec![day_info(n)];
        };
        let loot = row.first().and_then(Value::as_str).unwrap_or("");
        let amount = row.get(1).and_then(Value::as_i64).unwrap_or(0);
        p.d["mini_client"]["n"] = json!(n + 1);
        p.d["mini_client"]["day"] = json!(iso(today(now)));
        p.mark_dirty();
        log(&format!(
            "   Mini Client reward: day {} {loot} x{amount}",
            n + 1
        ));
        let mut msgs = grant(p, loot, amount);
        msgs.push(day_info(n + 1));
        msgs
    }

    // ------------------------------------------------------------ Monthly Deluxe
    /// `deluxe_list`: the running subscription's 28 days (the month it started in).
    fn deluxe_list(&self, p: &Profile, now: f64) -> Vec<Value> {
        let start =
            p.d.get("monthly_deluxe")
                .and_then(|s| s.get("start"))
                .and_then(Value::as_str)
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .unwrap_or_else(|| today(now));
        self.rr.deluxe_list(&start.format("%Y-%m").to_string())
    }

    /// `deluxe_day`: the day of the running subscription, -1 without one.
    fn deluxe_day(&self, p: &Profile, now: f64) -> i64 {
        let Some(st) = p.d.get("monthly_deluxe").filter(|v| v.is_object()) else {
            return -1;
        };
        let Some(start) = st
            .get("start")
            .and_then(Value::as_str)
            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        else {
            return -1;
        };
        let len = self.d["monthly_deluxe"].as_array().map_or(0, |a| a.len()) as i64;
        let d = (today(now) - start).num_days();
        if (0..len).contains(&d) { d } else { -1 }
    }

    fn deluxe_day_cmd(&self, p: &Profile, now: f64) -> Value {
        let st = p.d.get("monthly_deluxe").filter(|v| v.is_object());
        let d = self.deluxe_day(p, now);
        let claimed = st
            .and_then(|s| s.get("claimed"))
            .cloned()
            .unwrap_or(json!([]));
        if d >= 0 {
            json!({"_": "MonthlyDeluxeDayInfoCommand", "today": d, "daysClaimed": claimed,
                   "isClaimable": !ints(&claimed).contains(&d)})
        } else {
            json!({"_": "MonthlyDeluxeDayInfoCommand", "today": -1, "daysClaimed": [],
                   "isClaimable": false})
        }
    }

    fn deluxe_day_msg(&self, p: &Profile, now: f64) -> Msg {
        let mut v = self.deluxe_day_cmd(p, now);
        if let Some(o) = v.as_object_mut() {
            o.shift_remove("_");
        }
        ("MonthlyDeluxeDayInfoCommand".to_string(), v)
    }

    fn deluxe_info(&self, p: &Profile, now: f64) -> Msg {
        let st = p.d.get("monthly_deluxe").filter(|v| v.is_object());
        let d = self.deluxe_day(p, now);
        let left = if st.is_some() && d >= 0 {
            let start = st
                .and_then(|s| s.get("start"))
                .and_then(Value::as_str)
                .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
            let days = self.d["monthly_deluxe"].as_array().map_or(0, |a| a.len()) as i64;
            match start.and_then(|s| (s + chrono::TimeDelta::days(days)).and_hms_opt(0, 0, 0)) {
                Some(end) => (pytime::timestamp(end) - now) as i64,
                None => -(now as i64),
            }
        } else {
            -(now as i64)
        };
        let rows: Vec<Value> = self
            .deluxe_list(p, now)
            .iter()
            .filter_map(|r| {
                let a = r.as_array()?;
                Some(
                    json!({"_": "MonthlyDeluxeRewardModule", "lootId": a.first()?.as_str()?,
                             "amount": a.get(1)?.as_i64()?}),
                )
            })
            .collect();
        (
            "MonthlyDeluxeInfoCommand".to_string(),
            json!({"rewardList": rows, "dayInfoCommand": self.deluxe_day_cmd(p, now),
                   "timeInfoCommand": {"_": "MonthlyDeluxeTimeInfoCommand", "timeToPassEnd": left}}),
        )
    }

    /// `deluxe_roll`: the next month in storage takes the place of an expired subscription.
    fn deluxe_roll(&self, p: &mut Profile, now: f64) {
        let running = p.d.get("monthly_deluxe").is_some_and(|v| v.is_object());
        if !running || self.deluxe_day(p, now) >= 0 || p.resource(DELUXE_ITEM) <= 0.0 {
            return;
        }
        let left = p.resource(DELUXE_ITEM) as i64 - 1;
        if left <= 0 {
            if let Some(o) = p.d.get_mut("other_items").and_then(Value::as_object_mut) {
                o.shift_remove(DELUXE_ITEM);
            }
        } else if let Some(o) = p.d.get_mut("other_items").and_then(Value::as_object_mut) {
            o.insert(DELUXE_ITEM.into(), json!(left));
        }
        p.d["monthly_deluxe"] = json!({"start": iso(today(now)), "claimed": []});
        p.mark_dirty();
    }

    fn deluxe_claim(
        &self,
        p: &mut Profile,
        now: f64,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let d = self.deluxe_day(p, now);
        let claimed = p.d["monthly_deluxe"]["claimed"].clone();
        if d < 0 || ints(&claimed).contains(&d) {
            return vec![self.deluxe_day_msg(p, now)];
        }
        let list = self.deluxe_list(p, now);
        let Some(row) = list.get(d as usize).and_then(Value::as_array) else {
            return vec![self.deluxe_day_msg(p, now)];
        };
        let loot = row
            .first()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let amount = row.get(1).and_then(Value::as_i64).unwrap_or(0);
        if !p.d["monthly_deluxe"]["claimed"].is_array() {
            p.d["monthly_deluxe"]["claimed"] = json!([]);
        }
        if let Some(a) = p.d["monthly_deluxe"]["claimed"].as_array_mut() {
            a.push(json!(d));
        }
        p.mark_dirty();
        log(&format!(
            "   Monthly Deluxe day {}: {loot} x{amount}",
            d + 1
        ));
        let mut msgs = grant(p, &loot, amount);
        msgs.push(self.deluxe_day_msg(p, now));
        msgs
    }

    // ------------------------------------------------------------ Unity client reward
    fn unity_init(p: &mut Profile, now: f64) {
        if p.d.get("unity_reward").is_none() {
            p.d["unity_reward"] = json!({});
        }
        let empty = p.d["unity_reward"]
            .as_object()
            .is_some_and(|m| m.is_empty());
        if empty {
            p.d["unity_reward"] = json!({"start": iso(today(now)), "value": {},
                                          "done": [], "claimed": []});
            p.mark_dirty();
        }
    }

    fn unity_day(p: &Profile, now: f64) -> i64 {
        let start = p.d["unity_reward"]["start"]
            .as_str()
            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        start.map_or(0, |s| (today(now) - s).num_days())
    }

    /// `unity_list`: a day's quests with their condition states from the profile.
    fn unity_list(&self, st: &Value, quests: &[Value]) -> Value {
        let values = st
            .get("value")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let done = ints(&st["done"]);
        let claimed = ints(&st["claimed"]);
        let rows: Vec<Value> = quests
            .iter()
            .map(|q| {
                let id = q["id"].as_i64().unwrap_or(0);
                let vals = values
                    .get(&id.to_string())
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let completed = done.contains(&id);
                json!({"_": "EventQuestDefinitionModule",
                       "module": quest::with_state(q, &vals, completed),
                       "completed": completed,
                       "claimed": claimed.contains(&id)})
            })
            .collect();
        json!({"_": "EventQuestListCommand", "quests": rows})
    }

    fn unity_days(&self) -> &[Value] {
        self.d["unity_reward"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn unity_cmd(&self, p: &mut Profile, now: f64) -> Msg {
        Self::unity_init(p, now);
        let d = Self::unity_day(p, now);
        let unity = self.unity_days();
        let day = |i: usize| -> &[Value] {
            unity
                .get(i)
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };
        let st = p.d["unity_reward"].clone();
        let now_q: &[Value] = if (0..unity.len() as i64).contains(&d) {
            day(d as usize)
        } else {
            &[]
        };
        let after: Vec<Value> = ((d + 1).max(0) as usize..unity.len())
            .map(|i| self.unity_list(&st, day(i)))
            .collect();
        let before: Vec<Value> = (0..d.max(0).min(unity.len() as i64))
            .map(|i| self.unity_list(&st, day(i as usize)))
            .collect();
        (
            "EventUnityClientRewardQuestCommand".to_string(),
            json!({"nowQuests": self.unity_list(&st, now_q), "afterQuests": after,
                   "beforeQuests": before}),
        )
    }

    /// `unity_event`: advances the day's Unity reward quests with a game event (`daily_rewards.py: unity_event`).
    pub fn unity_event(
        &self,
        kind: &str,
        kw: &Map<String, Value>,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        Self::unity_init(p, now);
        let d = Self::unity_day(p, now);
        let days = self.unity_days().to_vec();
        if d < 0 || d as usize >= days.len() {
            return Vec::new();
        }
        let quests = days[d as usize].as_array().cloned().unwrap_or_default();
        let map_id = p.d["position"].get("mapId").and_then(Value::as_i64);
        let done_before = ints(&p.d["unity_reward"]["done"]);
        let mut msgs = Vec::new();
        let mut done = Vec::new();
        for q in &quests {
            let id = q["id"].as_i64().unwrap_or(0);
            if done_before.contains(&id) {
                continue;
            }
            let mut root = q["rootCase"].clone();
            let mut vals = p.d["unity_reward"]["value"]
                .as_object()
                .and_then(|m| m.get(&id.to_string()))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let (m, fin) = crate::quest_tracker::advance_with(
                p,
                &mut root,
                &mut vals,
                kind,
                kw,
                map_id,
                true,
                cal,
                now,
                None,
                &crate::quest_tracker::measure,
            );
            if !p.d["unity_reward"]["value"].is_object() {
                p.d["unity_reward"]["value"] = json!({});
            }
            if let Some(values) = p.d["unity_reward"]["value"].as_object_mut() {
                values.insert(id.to_string(), json!(vals));
            }
            p.mark_dirty();
            msgs.extend(m);
            if fin {
                done.push(id);
            }
        }
        for id in &done {
            if let Some(a) = p.d["unity_reward"]["done"].as_array_mut()
                && !a.iter().any(|v| v.as_i64() == Some(*id))
            {
                a.push(json!(id));
            }
            p.mark_dirty();
            msgs.push((
                "EventQuestCompletedCommand".to_string(),
                json!({"eventType": "UnityClientReward", "repeatableType": "DAILY"}),
            ));
            log(&format!("   Unity client reward quest finished: {id}"));
        }
        if !done.is_empty() {
            msgs.push(self.unity_cmd(p, now));
        }
        msgs
    }

    fn unity_claim(
        &self,
        p: &mut Profile,
        f: &Value,
        now: f64,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let qid = f.get("questId").and_then(Value::as_i64).unwrap_or(0);
        Self::unity_init(p, now);
        let quest = self
            .unity_days()
            .iter()
            .filter_map(Value::as_array)
            .flatten()
            .find(|q| q["id"].as_i64() == Some(qid))
            .cloned();
        let done = ints(&p.d["unity_reward"]["done"]);
        let claimed = ints(&p.d["unity_reward"]["claimed"]);
        let Some(q) = quest.filter(|_| done.contains(&qid) && !claimed.contains(&qid)) else {
            return vec![self.unity_cmd(p, now)];
        };
        p.d["unity_reward"]["claimed"]
            .as_array_mut()
            .expect("claimed")
            .push(json!(qid));
        p.mark_dirty();
        log(&format!("   Unity client reward claimed: {qid}"));
        let mut msgs = Vec::new();
        for r in q["rewards"].as_array().into_iter().flatten() {
            let loot = r["lootId"].as_str().unwrap_or("");
            let amount = r["amount"].as_i64().unwrap_or(0);
            msgs.extend(grant(p, loot, amount));
        }
        msgs.push(self.unity_cmd(p, now));
        msgs
    }

    // ------------------------------------------------------------ session
    /// `login_msgs`: the Monthly Deluxe, Unity and Mini Client windows (the group `PASS_LOGIN` replaces).
    pub fn login_msgs(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Vec<Msg> {
        self.deluxe_roll(p, now);
        let mut msgs = vec![self.deluxe_info(p, now), self.unity_cmd(p, now)];
        if let Some(m) = self.mini_info(cal, p, now) {
            msgs.push(m);
        }
        msgs
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        p: &mut Profile,
        cal: &EventCalendar,
        now: f64,
        grant: &mut dyn FnMut(&mut Profile, &str, i64) -> Vec<Msg>,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        match name {
            "MiniClientRewardClaimRequest" => Some(self.mini_claim(cal, p, now, grant, log)),
            "MonthlyDeluxeClaimRequest" => Some(self.deluxe_claim(p, now, grant, log)),
            "ClaimUnityClientRewardRequest" => Some(self.unity_claim(p, f, now, grant, log)),
            _ => None,
        }
    }
}
