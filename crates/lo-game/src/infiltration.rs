//! Infiltration (`infiltration.py`, `extra_events.json`): a hidden commando team on one of the player's company's
//! maps, found and destroyed within ten minutes, in the evening rounds (19-22). This part holds the round, its
//! status and the company scores; the commandos themselves are spawned on the map (`lo-world`).

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::map_links::MapLinks;
use chrono::Timelike;
use lo_core::pyrandom::Random;
use lo_core::pytime;
use lo_save::Profile;
use serde_json::{Value, json};

/// The event's key in `event_calendar` and `extra_events.json`.
pub const EVENT: &str = "infiltration";

/// The running round (`self.round`).
#[derive(Clone, Debug)]
pub struct Round {
    pub map: i64,
    pub class_name: String,
    pub kinds: Vec<String>,
    pub count: i64,
    pub killed: i64,
    pub end_time: f64,
    pub spawned: bool,
    /// The commandos' ids on the map.
    pub ids: Vec<i64>,
}

/// One session's infiltration system (`extra_events.py` creates it per session).
pub struct Infiltration {
    d: Value,
    pub round: Option<Round>,
    pub next_round: f64,
    /// Commandos killed by another player (on a shared map); counted by the tick.
    pub outside: i64,
    /// The next id given to a commando (`shared_maps.UID_BASE` above the world's own ids).
    pub next_id: i64,
}

impl Infiltration {
    pub fn new(d: Value) -> Infiltration {
        Infiltration {
            d,
            round: None,
            next_round: 0.0,
            outside: 0,
            next_id: 150_400_000,
        }
    }

    /// `reward_multiplier`: what a commando gives compared with the normal alien (2 by default).
    pub fn reward_multiplier(&self) -> f64 {
        let k = self.d["reward_multiplier"].as_f64().unwrap_or(2.0);
        if k > 0.0 { k } else { 1.0 }
    }

    /// The id to give the next commando.
    pub fn take_id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }

    /// `on_kill`: the map reports a dead alien; only the team's commandos count.
    #[allow(clippy::too_many_arguments)]
    pub fn on_killed(
        &mut self,
        id: i64,
        cal: &EventCalendar,
        p: &mut Profile,
        faction: i64,
        rng: &mut Random,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        if self.round.as_ref().is_some_and(|r| r.ids.contains(&id)) {
            self.killed(cal, p, faction, rng, now, log)
        } else {
            Vec::new()
        }
    }

    /// `active`: the Infiltration event is open on the calendar.
    pub fn active(cal: &EventCalendar, now: f64) -> bool {
        cal.active(now).contains(EVENT)
    }

    /// `in_slot`: the local hour is in the event's evening hours (19-22 by default).
    pub fn in_slot(&self, now: f64) -> bool {
        let Some(t) = pytime::from_timestamp(now) else {
            return false;
        };
        let h = t.hour() as f64 + t.minute() as f64 / 60.0;
        self.d["hours"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| Some((r.get(0)?.as_f64()?, r.get(1)?.as_f64()?)))
            .any(|(a, b)| a <= h && h < b)
    }

    /// Whether a round is set up (`self.round`).
    pub fn has_round(&self) -> bool {
        self.round.is_some()
    }

    /// `status_cmd`: the remaining commandos and the time left.
    pub fn status_cmd(&self, now: f64) -> Msg {
        match &self.round {
            None => (
                "InfiltrationStatusCommand".to_string(),
                json!({"currentNpcs": 0, "maxNpcs": 0, "secondsRemaining": 0}),
            ),
            Some(r) => (
                "InfiltrationStatusCommand".to_string(),
                json!({"currentNpcs": r.count - r.killed, "maxNpcs": r.count,
                       "secondsRemaining": (r.end_time - now).max(0.0) as i64}),
            ),
        }
    }

    /// `scores`: the company scores of this event period (`profile.infiltration.points`), created/reset as needed.
    fn scores(
        &self,
        cal: &EventCalendar,
        p: &mut Profile,
        now: f64,
    ) -> serde_json::Map<String, Value> {
        let span = cal.period(EVENT, now);
        let mut changed = false;
        if p.d.get("infiltration").is_none() {
            p.d["infiltration"] = json!({});
            changed = true;
        }
        let period = span.map(|(start, _)| start as i64);
        let out = {
            let d = p.d["infiltration"].as_object_mut().expect("infiltration");
            if let Some(period) = period
                && d.get("period").and_then(Value::as_i64) != Some(period)
            {
                d.insert("period".into(), json!(period));
                d.insert("points".into(), json!({"1": 0, "2": 0, "3": 0}));
                changed = true;
            }
            if !d.get("points").is_some_and(Value::is_object) {
                d.insert("points".into(), json!({"1": 0, "2": 0, "3": 0}));
                changed = true;
            }
            d.get("points")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        if changed {
            p.mark_dirty();
        }
        out
    }

    /// `score_cmd`: the sidebar's company scores.
    pub fn score_cmd(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Msg {
        let s = self.scores(cal, p, now);
        let list: Vec<Value> = ["1", "2", "3"]
            .iter()
            .map(|f| {
                json!({"_": "EventSummaryScoreCommand", "score": s.get(*f).and_then(Value::as_i64).unwrap_or(0),
                       "factionModule": {"_": "FactionModule", "faction": f.parse::<i64>().unwrap_or(0)}})
            })
            .collect();
        (
            "UpdateEventSummaryScoreCommand".to_string(),
            json!({"eventType": "Infiltration", "eventEnd": false, "scoreCommandList": list}),
        )
    }

    /// The score command for the ready bundle (`login_msgs`), without touching the profile's period by itself.
    pub fn login_msgs(&self, cal: &EventCalendar, p: &mut Profile, now: f64) -> Vec<Msg> {
        if Self::active(cal, now) {
            vec![self.status_cmd(now), self.score_cmd(cal, p, now)]
        } else {
            Vec::new()
        }
    }

    /// `map_for`: the player's company's map of a class (`X-2` …).
    fn map_for(&self, links: &MapLinks, cls: &str, faction: i64) -> i64 {
        links
            .names
            .keys()
            .copied()
            .find(|m| links.map_class(*m) == cls && links.company(*m) == Some(faction))
            .unwrap_or(0)
    }

    /// `start_round`: a new commando team on a random class of the player's company; -> the spawn notice and the
    /// status. The commandos are placed by the map task when the player is on that map.
    pub fn start_round(
        &mut self,
        now: f64,
        links: &MapLinks,
        faction: i64,
        rng: &mut Random,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let classes: Vec<String> = strings(&self.d["maps"]);
        let classes = if classes.is_empty() {
            vec!["X-2".to_string()]
        } else {
            classes
        };
        let class_name = rng.choice(&classes).clone();
        let pool = strings(&self.d["kinds"]);
        let n = self.d["count"].as_i64().unwrap_or(6).max(1);
        let mut kinds: Vec<String> = (0..n)
            .map(|_| {
                if pool.is_empty() {
                    "75".to_string()
                } else {
                    rng.choice(&pool).clone()
                }
            })
            .collect();
        if let Some(boss) = self.d.get("hidden_boss")
            && let Some(kind) = boss.get("type").and_then(Value::as_str)
            && rng.uniform(0.0, 1.0) < boss["probability"].as_f64().unwrap_or(0.0)
        {
            let i = rng.randint(0, n - 1) as usize;
            kinds[i] = kind.to_string();
        }
        let map = self.map_for(links, &class_name, faction);
        let duration = self.d["duration_sec"].as_f64().unwrap_or(600.0);
        self.round = Some(Round {
            map,
            class_name,
            kinds,
            count: n,
            killed: 0,
            end_time: now + duration,
            spawned: false,
            ids: Vec::new(),
        });
        log(&format!(
            "   Infiltration: commando team {} ({})",
            links.name(map),
            n
        ));
        vec![
            (
                "LegacyModule".to_string(),
                json!({"message": format!("0|A|STM|msg_infiltration_spawned_map_single|%MAP%|{}", links.name(map))}),
            ),
            self.status_cmd(now),
        ]
    }

    /// `round_over`: the player's company scores one; the other companies are virtual (50%).
    pub fn round_over(
        &self,
        won: bool,
        cal: &EventCalendar,
        p: &mut Profile,
        faction: i64,
        rng: &mut Random,
        now: f64,
    ) -> Vec<Msg> {
        let mut s = self.scores(cal, p, now);
        if won {
            let k = faction.to_string();
            let v = s.get(&k).and_then(Value::as_i64).unwrap_or(0) + 1;
            s.insert(k, json!(v));
        }
        for f in ["1", "2", "3"] {
            if f != faction.to_string() && rng.uniform(0.0, 1.0) < 0.5 {
                let v = s.get(f).and_then(Value::as_i64).unwrap_or(0) + 1;
                s.insert(f.to_string(), json!(v));
            }
        }
        if let Some(d) = p.d["infiltration"].as_object_mut() {
            d.insert("points".into(), json!(s));
        }
        p.mark_dirty();
        vec![self.score_cmd(cal, p, now)]
    }

    /// `killed`: one of the team's commandos died -> status, then the success and the score when it was the last.
    pub fn killed(
        &mut self,
        cal: &EventCalendar,
        p: &mut Profile,
        faction: i64,
        rng: &mut Random,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let finished = {
            let Some(r) = &mut self.round else {
                return Vec::new();
            };
            r.killed += 1;
            if r.killed >= r.count {
                r.end_time = now;
            }
            r.killed >= r.count
        };
        let mut msgs = vec![self.status_cmd(now)];
        if finished {
            log("   Infiltration: team destroyed");
            msgs.push((
                "LegacyModule".to_string(),
                json!({"message": "0|A|STM|msg_infiltration_success"}),
            ));
            self.round = None;
            self.next_round = now + self.d["interval_sec"].as_f64().unwrap_or(120.0);
            msgs.extend(self.round_over(true, cal, p, faction, rng, now));
        }
        msgs
    }

    /// `tick`: the escape at the end of the time, the next round in the evening slot, the outside kills.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        now: f64,
        cal: &EventCalendar,
        links: &MapLinks,
        faction: i64,
        p: &mut Profile,
        rng: &mut Random,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let mut msgs = Vec::new();
        while self.outside > 0 {
            self.outside -= 1;
            msgs.extend(self.killed(cal, p, faction, rng, now, log));
        }
        if !msgs.is_empty() {
            return msgs;
        }
        if !Self::active(cal, now) {
            self.round = None;
            return Vec::new();
        }
        let escaped = self
            .round
            .as_ref()
            .filter(|r| now >= r.end_time)
            .map(|r| (r.killed, r.count));
        if let Some((killed, count)) = escaped {
            log(&format!("   Infiltration: team escaped ({killed}/{count})"));
            let mut msgs = vec![(
                "LegacyModule".to_string(),
                json!({"message": "0|A|STM|msg_infiltration_defeat"}),
            )];
            self.round = None;
            let interval = self.d["interval_sec"].as_f64().unwrap_or(120.0);
            self.next_round = now + interval;
            msgs.push(self.status_cmd(now));
            msgs.extend(self.round_over(false, cal, p, faction, rng, now));
            return msgs;
        }
        if self.round.is_none() && self.in_slot(now) && now >= self.next_round {
            return self.start_round(now, links, faction, rng, log);
        }
        Vec::new()
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}
