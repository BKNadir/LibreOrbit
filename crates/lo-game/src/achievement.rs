//! Achievements and titles (`achievement.py`): the profile's counters, the sync computed from the profile (level,
//! P.E.T. level, 3D view, equipped items), the completion levels and the client's list.
//!
//! Ported so far: what `AchievementListRequest` needs (sync, levels, titles and the list). The other game events
//! (kills, boxes, gates, quests …) come with the world; `measure` understands the classes the sync uses.

use crate::bundles::Msg;
use crate::items::ItemData;
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

/// Condition class -> the events that advance it (`KINDS`).
const KINDS: [(&str, &[&str]); 40] = [
    ("Currency", &["gain"]),
    ("AvatarTypeKill", &["kill"]),
    ("NpcTypeDestroyed", &["kill"]),
    ("Collect", &["box"]),
    ("AssetCollect", &["box_ammo"]),
    ("Quest", &["quest"]),
    ("QuestDeathless", &["quest"]),
    ("QuestSelection", &["quest"]),
    ("DiscoverMaps", &["map"]),
    ("Gatejumps", &["jump"]),
    ("Distance", &["distance"]),
    ("AmmoShots", &["shot"]),
    ("Damage", &["damage"]),
    ("Playtime", &["minute"]),
    ("PlaytimeOnEnemyMap", &["minute"]),
    ("MapTypeCheck", &["minute"]),
    ("DroneFormationChange", &["formation"]),
    ("DroneFormationDroneAmount", &["formation"]),
    ("EquipItem", &["equip"]),
    ("GalaxyGateDone", &["gate"]),
    ("Destruction", &["death"]),
    ("KilledByAvatarType", &["death"]),
    ("Level", &["level", "pet_level"]),
    ("AbilityType", &["ability"]),
    ("LaserTypeUsage", &["laser_types"]),
    ("TutorialFinished", &["tutorial"]),
    ("PlayerCloaked", &["cloak_minute"]),
    ("ChainImpulse", &["chain_kill"]),
    ("LevelAbsolute", &["season_level"]),
    ("Dispatch", &["dispatch"]),
    ("NPCSelectionKill", &["kill"]),
    ("EventScore", &["event_score"]),
    ("BuildRecipe", &["assembly_collect"]),
    ("TriggerMine", &["shot"]),
    ("CollectPackage", &["package"]),
    ("ClearGalaxyGateWave", &["gate_wave"]),
    ("Uses3D", &["display"]),
    ("EggTriggerCount", &["egg"]),
    ("PublicWorldBossCondition", &["wb_heal", "wb_damage"]),
    ("Influence", &["influence"]),
];
/// Event groups always open (`ALWAYS_GROUPS`).
const ALWAYS_GROUPS: [&str; 2] = ["EVENT_ETERNALGATE", "EVENT_SECRET"];
/// The number of `nextAchievements` rows (`NEXT`).
const NEXT: usize = 7;
/// Event titles outside the table: 2000 + crc32 % 30000.
const EVENT_TITLE_BASE: i64 = 2000;

/// What an event carries for `measure` (the fields the sync and the ported classes need).
#[derive(Default)]
pub struct Kw {
    pub value: i64,
    pub use2d: Option<bool>,
    pub items: Vec<String>,
}

pub struct Achievement {
    ach: Map<String, Value>,
    titles: Map<String, Value>,
    /// id -> title key (the inverse of `TITLES`, and the event titles computed at runtime).
    title_keys: Map<String, Value>,
}

fn int(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .unwrap_or(0)
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// `param(c, k)`: a condition's parameter list.
fn param<'a>(c: &'a Value, k: &str) -> &'a [Value] {
    c.get("parameters")
        .and_then(|p| p.get(k))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn now_text(now: f64) -> String {
    lo_core::pytime::from_timestamp(now)
        .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

impl Achievement {
    pub fn load(data: &GameData) -> Result<Achievement, String> {
        let d = data
            .raw("achievements.json")
            .map_err(|e| format!("achievements.json: {e}"))?;
        let titles = d["titles"].as_object().cloned().unwrap_or_default();
        let mut title_keys = Map::new();
        for (k, v) in &titles {
            if let Some(id) = v.as_i64() {
                title_keys.insert(id.to_string(), json!(k));
            }
        }
        Ok(Achievement {
            ach: d["achievements"].as_object().cloned().unwrap_or_default(),
            titles,
            title_keys,
        })
    }

    /// `in_season`: event and Season Pass achievements only while their event is open; the calendar-less ones always.
    fn in_season(a: &Value) -> bool {
        let group = a["group"].as_str().unwrap_or("");
        let seasonal = group.starts_with("EVENT_")
            || group.starts_with("SEASONPASS")
            || a.get("event").is_some_and(|e| !e.is_null());
        !seasonal || ALWAYS_GROUPS.contains(&group)
    }

    fn state(p: &mut Profile) -> &mut Map<String, Value> {
        if p.d.get("achievements").is_none() {
            p.d["achievements"] = json!({"score": {}, "set": {}, "level": {}, "date": {},
                                          "titles": [], "title": -1});
        }
        let st = p.d["achievements"].as_object_mut().expect("achievements");
        for k in ["score", "set", "level", "date"] {
            if st.get(k).and_then(Value::as_object).is_none() {
                st.insert(k.to_string(), json!({}));
            }
        }
        if st.get("titles").and_then(Value::as_array).is_none() {
            st.insert("titles".into(), json!([]));
        }
        if st.get("title").is_none() {
            st.insert("title".into(), json!(-1));
        }
        st
    }

    fn level(p: &Profile, aid: &str) -> i64 {
        p.d["achievements"]["level"].get(aid).map(int).unwrap_or(0)
    }

    fn current<'a>(&'a self, p: &Profile, aid: &str) -> Option<&'a Value> {
        let a = self.ach.get(aid)?;
        let lv = Self::level(p, aid);
        a["levels"].as_array()?.get(lv as usize)
    }

    fn target(c: &Value) -> i64 {
        if let Some(set) = c.get("set").and_then(Value::as_array) {
            return set.len() as i64;
        }
        c.get("value").map(int).unwrap_or(1)
    }

    fn score(&self, p: &Profile, aid: &str, c: Option<&Value>) -> i64 {
        if let Some(c) = c
            && let Some(set) = c.get("set").and_then(Value::as_array)
        {
            let have: Vec<&Value> = p.d["achievements"]["set"]
                .get(aid)
                .and_then(Value::as_array)
                .map(|a| a.iter().collect())
                .unwrap_or_default();
            return set.iter().filter(|v| have.contains(v)).count() as i64;
        }
        p.d["achievements"]["score"].get(aid).map(int).unwrap_or(0)
    }

    fn met(&self, p: &Profile, aid: &str, c: Option<&Value>) -> bool {
        let Some(c) = c else { return false };
        let class = c["class_name"].as_str().unwrap_or("");
        if class.is_empty() || class == "IgnoredCondition" {
            return false;
        }
        let s = self.score(p, aid, Some(c));
        if c.get("operator").and_then(Value::as_str) == Some(">") {
            s > Self::target(c)
        } else {
            s >= Self::target(c)
        }
    }

    /// `measure`: how the sync's events advance a condition (the other classes come with the world).
    fn measure(c: &Value, kind: &str, kw: &Kw) -> Option<(&'static str, i64)> {
        match c["class_name"].as_str().unwrap_or("") {
            "Level" => {
                if c.get("incident").and_then(Value::as_str) != Some("LEVEL") {
                    return None;
                }
                let who = if kind == "level" { "PLAYER" } else { "PET" };
                (param(c, "avatar").iter().any(|v| v.as_str() == Some(who)))
                    .then_some(("set", kw.value))
            }
            "Uses3D" => (kw.use2d == Some(false)).then_some(("set", 1)),
            "EquipItem" => {
                let set: Vec<&str> = param(c, "item").iter().filter_map(Value::as_str).collect();
                set.iter()
                    .any(|x| kw.items.iter().any(|i| i == x))
                    .then_some(("set", 1))
            }
            _ => None,
        }
    }

    /// `event`: the counters and the completed levels -> the achievements advanced and their client notices
    /// (`0|A|ACG|<achievement>_<grade>|<count>`).
    pub fn event(
        &self,
        kind: &str,
        kw: &Kw,
        p: &mut Profile,
        now: f64,
        log: &dyn Fn(&str),
    ) -> (Vec<(String, i64)>, Vec<Msg>) {
        let mut changed: Vec<String> = Vec::new();
        for (aid, a) in &self.ach {
            if !a.get("enabled").is_some_and(lo_core::settings::truthy) || !Self::in_season(a) {
                continue;
            }
            let Some(c) = self.current(p, aid).cloned() else {
                continue;
            };
            let Some(events) = KINDS
                .iter()
                .find(|(class, _)| Some(*class) == c["class_name"].as_str())
                .map(|(_, e)| *e)
            else {
                continue;
            };
            if !events.contains(&kind) {
                continue;
            }
            let Some((op, v)) = Self::measure(&c, kind, kw) else {
                continue;
            };
            let skip = {
                let st = Self::state(p);
                match op {
                    "add" => {
                        let cur = st["score"].get(aid.as_str()).map(int).unwrap_or(0);
                        st["score"][aid.as_str()] = json!(cur + v);
                        false
                    }
                    "set" => {
                        if st["score"].get(aid.as_str()).map(int) == Some(v) {
                            true
                        } else {
                            st["score"][aid.as_str()] = json!(v);
                            false
                        }
                    }
                    _ => true,
                }
            };
            if skip {
                continue;
            }
            let date = now_text(now);
            Self::state(p)["date"][aid.as_str()] = json!(date);
            changed.push(aid.clone());
        }
        if !changed.is_empty() {
            p.mark_dirty();
        }
        self.advance(&changed, p, now, log)
    }

    /// `advance`: the levels whose condition holds and their titles (`legacy` notices are held while the map is not
    /// loaded; the completion logs are written). Returns the completed levels and their `0|A|ACG` notices.
    fn advance(
        &self,
        aids: &[String],
        p: &mut Profile,
        now: f64,
        log: &dyn Fn(&str),
    ) -> (Vec<(String, i64)>, Vec<Msg>) {
        let mut done = Vec::new();
        let mut msgs = Vec::new();
        let mut todo: Vec<String> = aids.to_vec();
        while !todo.is_empty() {
            let aid = todo.remove(0);
            loop {
                let c = self.current(p, &aid).cloned();
                if !self.met(p, &aid, c.as_ref()) {
                    break;
                }
                let Some(c) = c else { break };
                let lv = Self::level(p, &aid) + 1;
                let date = now_text(now);
                {
                    let st = Self::state(p);
                    st["level"][aid.as_str()] = json!(lv);
                    st["date"][aid.as_str()] = json!(date);
                    if let Some(title) = c.get("title").and_then(Value::as_str) {
                        let titles = st["titles"].as_array_mut().expect("titles");
                        if !titles.iter().any(|t| t.as_str() == Some(title)) {
                            titles.push(json!(title));
                        }
                    }
                }
                p.mark_dirty();
                let points = c.get("points").map(int).unwrap_or(0);
                let title = c
                    .get("title")
                    .and_then(Value::as_str)
                    .map(|t| format!(", unvan {t}"))
                    .unwrap_or_default();
                log(&format!(
                    "   achievement: {aid} level {lv} (+{points} points{title})"
                ));
                // the client looks the text and icon up by the XML's grade (`advance` in achievement.py)
                let grade = c.get("grade").map(int).unwrap_or(lv);
                msgs.push((
                    "LegacyModule".to_string(),
                    json!({"message": format!("0|A|ACG|{aid}_{grade}|{}", Self::target(&c))}),
                ));
                done.push((aid.clone(), lv));
            }
        }
        (done, msgs)
    }

    fn info(&self, p: &Profile, aid: &str, level: i64, score: i64) -> Value {
        json!({"_": "AchievementInfoCommand",
               "lastUpdate": p.d["achievements"]["date"].get(aid).cloned().unwrap_or(json!("")),
               "achievementId": aid, "level": level, "score": score})
    }

    /// `list_cmd`: completed, running, the seven next and the titles.
    fn list_cmd(&self, p: &Profile) -> Msg {
        let mut done = Vec::new();
        let mut running: Vec<(f64, Value)> = Vec::new();
        for (aid, a) in &self.ach {
            if !a.get("enabled").is_some_and(lo_core::settings::truthy) {
                continue;
            }
            let lv = Self::level(p, aid);
            if lv > 0
                && let Some(c) = a["levels"].as_array().and_then(|l| l.get(lv as usize - 1))
            {
                done.push(self.info(p, aid, lv, Self::target(c)));
            }
            if let Some(c) = self.current(p, aid)
                && c["class_name"].as_str().is_some_and(|s| !s.is_empty())
            {
                let s = self.score(p, aid, Some(c));
                if s > 0 {
                    let ratio = s as f64 / Self::target(c).max(1) as f64;
                    running.push((ratio, self.info(p, aid, lv + 1, s)));
                }
            }
        }
        running.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let next: Vec<Value> = running.iter().take(NEXT).map(|(_, v)| v.clone()).collect();
        let titles: Vec<Value> = p.d["achievements"]["titles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|k| {
                self.titles
                    .get(k)
                    .and_then(Value::as_i64)
                    .map(|id| json!({"_": "AchievementTitleCommand", "key": k, "id": id}))
            })
            .collect();
        (
            "AchievementListCommand".to_string(),
            json!({"unlockAchievements2": [], "nextAchievements": next,
                   "displayTitleId": p.d["achievements"]["title"],
                   "titleCommandList": titles, "list": done,
                   "unlockAchievements1": running.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>()}),
        )
    }

    /// `title_id`: the title's id (the table's, or 2000 + crc32 for an event title, stable across starts).
    fn title_id(&self, key: &str) -> i64 {
        if let Some(id) = self.titles.get(key).and_then(Value::as_i64) {
            return id;
        }
        EVENT_TITLE_BASE + i64::from(lo_save::mutate::pycrc::crc32(key.as_bytes())) % 30000
    }

    /// `TITLE_KEYS.get(id)`: the table's title, or an event title the player owns (`titles`).
    fn key_of(&self, p: &Profile, id: i64) -> Option<String> {
        if let Some(k) = self.title_keys.get(&id.to_string()).and_then(Value::as_str) {
            return Some(k.to_string());
        }
        p.d["achievements"]["titles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find(|k| self.title_id(k) == id)
            .map(str::to_string)
    }

    /// The player's title command (`achievement.title_msgs`).
    pub fn title_msgs(&self, p: &Profile, items: &ItemData) -> Vec<Msg> {
        let title = int(&p.d["achievements"]["title"]);
        let Some(key) = self.key_of(p, title) else {
            return Vec::new();
        };
        let uid = p.user_id().unwrap_or(0);
        let (n, m) = items.legacy(&format!("0|n|t|{uid}|{title}|{key}"));
        vec![(n.to_string(), m)]
    }

    /// `AchievementListRequest`: the title change, then the sync and the list.
    pub fn request(
        &self,
        f: &Value,
        p: &mut Profile,
        items: &ItemData,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        Self::state(p);
        let t = int(f.get("displayTitleId").unwrap_or(&Value::Null));
        let mut msgs = Vec::new();
        if t != 0 && t != int(&p.d["achievements"]["title"]) {
            let owned = self.key_of(p, t).is_some_and(|key| {
                p.d["achievements"]["titles"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|v| v.as_str() == Some(key.as_str()))
            });
            if t == -1 || owned {
                Self::state(p).insert("title".into(), json!(t));
                p.mark_dirty();
                msgs = self.title_msgs(p, items);
                if msgs.is_empty() {
                    let uid = p.user_id().unwrap_or(0);
                    let (n, m) = items.legacy(&format!("0|n|trm|{uid}"));
                    msgs.push((n.to_string(), m));
                }
                let key = self.key_of(p, t).unwrap_or_else(|| "none".to_string());
                log(&format!("   unvan: {key}"));
            } else {
                log(&format!("   title not selected: {t} is not owned"));
            }
        }
        msgs.extend(self.sync(p, now, log));
        let mut out = vec![self.list_cmd(p)];
        out.append(&mut msgs);
        out
    }

    /// `sync`: player and P.E.T. level, 3D view, equipped items (and the drones' designs) -> the client notices.
    pub fn sync(&self, p: &mut Profile, now: f64, log: &dyn Fn(&str)) -> Vec<Msg> {
        let mut msgs = Vec::new();
        let level = p.d["pilot"].get("level").map(int).unwrap_or(1);
        let (_, m) = self.event(
            "level",
            &Kw {
                value: level,
                ..Kw::default()
            },
            p,
            now,
            log,
        );
        msgs.extend(m);
        if p.d.get("pet").is_some_and(lo_core::settings::truthy) {
            let lv = p.d["pet"].get("level").map(int).unwrap_or(0);
            let (_, m) = self.event(
                "pet_level",
                &Kw {
                    value: lv,
                    ..Kw::default()
                },
                p,
                now,
                log,
            );
            msgs.extend(m);
        }
        let mut items: Vec<String> =
            p.d.get("equipment")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .flat_map(|(_, v)| strings(Some(v)))
                .collect();
        for d in
            p.d.get("drones")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        {
            for k in ["design", "visual"] {
                if let Some(loot) = d.get(k).and_then(Value::as_str)
                    && !loot.is_empty()
                {
                    items.push(loot.to_string());
                }
            }
        }
        let use2d =
            p.d.get("settings")
                .and_then(|s| s.get("displaySettingsModule"))
                .and_then(|d| d.get("displayUse2d"))
                .and_then(Value::as_bool);
        let (_, m) = self.event(
            "display",
            &Kw {
                use2d,
                ..Kw::default()
            },
            p,
            now,
            log,
        );
        msgs.extend(m);
        let (_, m) = self.event(
            "equip",
            &Kw {
                items,
                ..Kw::default()
            },
            p,
            now,
            log,
        );
        msgs.extend(m);
        msgs
    }
}
