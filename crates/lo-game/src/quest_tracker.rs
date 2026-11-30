//! Quest progress by game events (`quest_tracker.py`): the measurement of an event against a condition, the advance of a
//! quest's conditions, the condition updates and the DURING_EVENT/ON_MAP sub-conditions.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::quest;
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::Mutex;

/// `ON_MAP` / `DURING_EVENT`: the sub-condition types.
pub const ON_MAP: i64 = 77;
pub const DURING_EVENT: i64 = 97;
/// `THROTTLE_SEC` and the frequent events.
pub const THROTTLE_SEC: f64 = 1.0;
const FREQUENT: [&str; 5] = [
    "damage",
    "damage_taken",
    "damage_player",
    "distance",
    "ammo",
];
/// `EVENT_NAMES`: a sub-condition's name -> the calendar's key.
const EVENT_NAMES: [(&str, &str); 1] = [("HitacAssault2016", "hitac")];
/// `OLD_ORE`: the ore loot -> the client's old ore id.
const OLD_ORE: [(&str, &str); 10] = [
    ("resource_ore_prometium", "1"),
    ("resource_ore_endurium", "2"),
    ("resource_ore_terbium", "3"),
    ("resource_ore_xenomit", "4"),
    ("resource_ore_prometid", "11"),
    ("resource_ore_duranium", "12"),
    ("resource_ore_promerium", "13"),
    ("resource_ore_seprom", "14"),
    ("resource_ore_palladium", "15"),
    ("resource_ore_osmium", "42"),
];
/// `ORE_LOOT`: the server's ore index -> its loot.
const ORE_LOOT: [(i64, &str); 9] = [
    (0, "resource_ore_prometium"),
    (1, "resource_ore_endurium"),
    (2, "resource_ore_terbium"),
    (3, "resource_ore_xenomit"),
    (4, "resource_ore_prometid"),
    (5, "resource_ore_duranium"),
    (6, "resource_ore_promerium"),
    (7, "resource_ore_seprom"),
    (8, "resource_ore_palladium"),
];

/// `LAST_SENT`: (profile, condition) -> the last send (the throttle of frequent events).
static LAST_SENT: Mutex<Option<std::collections::HashMap<(usize, i64), f64>>> = Mutex::new(None);

/// A quest's measure (`advance_with`'s `measure` argument).
pub type MeasureFn = dyn Fn(&Value, &str, &Map<String, Value>, Option<i64>) -> Measure;
pub type MeasureRef<'a> = dyn Fn(&Value, &str, &Map<String, Value>, Option<i64>) -> Measure + 'a;

/// The measurement of an event against a condition.
#[derive(Debug, Clone, PartialEq)]
pub enum Measure {
    Zero,
    Add(f64),
    Set(i64),
}

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
        Value::Null => "None".into(),
        other => other.to_string(),
    }
}

fn int(v: Option<&Value>) -> i64 {
    v.and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f as i64))
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    })
    .unwrap_or(0)
}

fn kw_int(kw: &Map<String, Value>, key: &str) -> i64 {
    int(kw.get(key))
}

fn kw_str(kw: &Map<String, Value>, key: &str) -> String {
    kw.get(key).map(s).unwrap_or_default()
}

/// `ammo_kind`: the client's ammo type (1 laser, 2 rocket, 3 mine, 4 others).
pub fn ammo_kind(loot: &str) -> String {
    if loot.starts_with("ammunition_laser_") {
        "1".into()
    } else if loot.starts_with("ammunition_rocket_")
        || loot.starts_with("ammunition_rocketlauncher_")
    {
        "2".into()
    } else if loot.starts_with("ammunition_mine_") {
        "3".into()
    } else {
        "4".into()
    }
}

/// `counted`: the items of a `[count, item ...]` match.
pub fn counted(m: &[Value]) -> Vec<String> {
    m.iter().skip(1).map(s).collect()
}

fn matches(c: &Value) -> Vec<String> {
    c["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .collect()
}

fn sub(c: &Value, kind: i64) -> Option<&Value> {
    c["subConditions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["type"].as_i64() == Some(kind))
}

/// `measure`: how much this event advances the condition.
pub fn measure(c: &Value, kind: &str, kw: &Map<String, Value>, map_id: Option<i64>) -> Measure {
    if let Some(on_map) = sub(c, ON_MAP) {
        let wanted = kw
            .get("map")
            .map(s)
            .or_else(|| map_id.map(|m| m.to_string()))
            .unwrap_or_default();
        let list: Vec<String> = on_map["matches"]
            .as_array()
            .into_iter()
            .flatten()
            .map(s)
            .collect();
        if !list.contains(&wanted) {
            return Measure::Zero;
        }
    }
    let t = c["type"].as_i64().unwrap_or(0);
    let m = matches(c);
    let has = |x: &str| m.iter().any(|y| y == x);
    match t {
        1 if kind == "minute" => Measure::Add(60000.0),
        1 if kind == "login" => Measure::Add(1.0),
        3 if kind == "minute" => Measure::Add(60000.0),
        6 if kind == "kill" && kw_str(kw, "avatar") != "Human" => {
            if m.is_empty() || has(&kw_str(kw, "npc")) {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        7 if kind == "damage" => Measure::Add(kw_int(kw, "count") as f64),
        9 if kind == "damage_taken" => Measure::Add(kw_int(kw, "count") as f64),
        12 | 13 if kind == "distance" => Measure::Add(kw_int(kw, "count") as f64),
        20 | 22 if kind == "ammo" => {
            if m.is_empty() || m[0] == "0" || m[0] == ammo_kind(&kw_str(kw, "loot")) {
                Measure::Add(kw_int(kw, "count") as f64)
            } else {
                Measure::Zero
            }
        }
        23 if kind == "loot" && kw.get("box").is_some_and(lo_core::settings::truthy) => {
            let ore = m.get(4).cloned().unwrap_or_else(|| "0".into());
            let first_ok = m.iter().take(3).all(|x| x.is_empty() || x == "0");
            let loot = kw_str(kw, "loot");
            let old = OLD_ORE
                .iter()
                .find(|(l, _)| *l == loot)
                .map(|(_, o)| *o)
                .unwrap_or("");
            if first_ok && (ore.is_empty() || ore == "0" || ore == old) {
                Measure::Add(kw_int(kw, "amount") as f64)
            } else {
                Measure::Zero
            }
        }
        24 if kind == "steal" => Measure::Add(1.0),
        27 if kind == "kill" && kw_str(kw, "avatar") != "Human" => {
            if m.is_empty() || has(&kw_str(kw, "npc")) {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        29 if kind == "damage" => {
            let ids: Vec<String> = m.iter().skip(1).cloned().collect();
            if ids.is_empty() || ids.contains(&kw_str(kw, "npc")) {
                Measure::Add(kw_int(kw, "count") as f64)
            } else {
                Measure::Zero
            }
        }
        30 if kind == "damage_player" => Measure::Add(kw_int(kw, "count") as f64),
        34 if kind == "map" => {
            if m.is_empty() || has(&kw_str(kw, "map")) {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        35 if kind == "death" => Measure::Add(1.0),
        42 if kind == "jump" => Measure::Add(1.0),
        51 if kind == "cargo" => Measure::Add(1.0),
        52 if kind == "sell" => {
            let ore = kw_int(kw, "ore");
            let loot = ORE_LOOT
                .iter()
                .find(|(i, _)| *i == ore)
                .map(|(_, l)| *l)
                .unwrap_or("");
            let old = OLD_ORE
                .iter()
                .find(|(l, _)| *l == loot)
                .map(|(_, o)| *o)
                .unwrap_or("");
            if m.is_empty() || has(old) {
                Measure::Add(kw_int(kw, "amount") as f64)
            } else {
                Measure::Zero
            }
        }
        53 if kind == "level" => Measure::Set(kw_int(kw, "value")),
        55 if kind == "bonus" => Measure::Add(1.0),
        56 if kind == "quest" => {
            if m.is_empty() || has(&kw_str(kw, "id")) {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        66 if kind == "clan" => Measure::Add(1.0),
        67 if kind == "loot" => {
            if m.is_empty() || has(&kw_str(kw, "loot")) {
                Measure::Add(kw_int(kw, "amount") as f64)
            } else {
                Measure::Zero
            }
        }
        68 if kind == "gate" => {
            if kw_str(kw, "type") == "STARTER_GATE" {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        72 if kind == "ore_update" => {
            if m.len() > 1
                && m[0] == kw_str(kw, "type")
                && kw_str(kw, "ore") == format!("resource_ore_{}", m[1].to_lowercase())
            {
                Measure::Add(kw_int(kw, "amount").max(1) as f64)
            } else {
                Measure::Zero
            }
        }
        80 if kind == "gate" => {
            let names: Vec<String> = m.iter().skip(1).cloned().collect();
            if names.is_empty() || names.contains(&kw_str(kw, "type").replace("_GATE", "")) {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        85 if kind == "assembly_collect" => {
            if m.is_empty() || has(&kw_str(kw, "recipe")) {
                Measure::Add(kw_int(kw, "count").max(1) as f64)
            } else {
                Measure::Zero
            }
        }
        87 if kind == "objective" => Measure::Add(1.0),
        89 if kind == "spend" || kind == "ammo" => {
            if m.is_empty() || has(&kw_str(kw, "loot")) {
                Measure::Add(kw_int(kw, "count") as f64)
            } else {
                Measure::Zero
            }
        }
        95 if kind == "sp_quest" => {
            if m.is_empty() || m[0] == kw_str(kw, "category") {
                Measure::Add(1.0)
            } else {
                Measure::Zero
            }
        }
        96 if kind == "login" => Measure::Add(1.0),
        100 if kind == "recharge" => Measure::Add(1.0),
        _ => Measure::Zero,
    }
}

/// `during_event`: whether the DURING_EVENT sub-condition's event is open (otherwise true).
pub fn during_event(c: &Value, cal: &EventCalendar, now: f64) -> bool {
    let Some(d) = sub(c, DURING_EVENT) else {
        return true;
    };
    let active = cal.active(now);
    d["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .any(|n| {
            let key = EVENT_NAMES
                .iter()
                .find(|(a, _)| *a == n)
                .map(|(_, k)| *k)
                .unwrap_or(n.as_str());
            active.contains(key) || cal.has_type(&n, now) || cal.has_type(key, now)
        })
}

/// `cond_update`: `QuestConditionUpdateCommand`.
pub fn cond_update(cid: i64, value: Value, active: bool, completed: bool) -> Msg {
    (
        "QuestConditionUpdateCommand".to_string(),
        json!({"questConditionId": cid, "state": {
            "_": "QuestConditionStateModule",
            "currentValue": value,
            "active": active,
            "completed": completed,
        }}),
    )
}

fn flag_map(
    root: &Value,
    vals: &Map<String, Value>,
) -> std::collections::HashMap<String, (bool, bool)> {
    let mut flags = std::collections::HashMap::new();
    quest::evaluate(root, vals, true, &mut flags);
    flags
}

/// `advance`: advances a quest's conditions with the event -> (messages, whether completed).
#[allow(clippy::too_many_arguments)]
pub fn advance(
    p: &mut Profile,
    root: &mut Value,
    vals: &mut Map<String, Value>,
    kind: &str,
    kw: &Map<String, Value>,
    map_id: Option<i64>,
    notify: bool,
    cal: &EventCalendar,
    now: f64,
    only: Option<&HashSet<i64>>,
) -> (Vec<Msg>, bool) {
    advance_with(
        p, root, vals, kind, kw, map_id, notify, cal, now, only, &measure,
    )
}

/// `advance` with the caller's measure (`fn=measure`, e.g. the Battle Pass's mappings).
#[allow(clippy::too_many_arguments)]
pub fn advance_with(
    p: &mut Profile,
    root: &mut Value,
    vals: &mut Map<String, Value>,
    kind: &str,
    kw: &Map<String, Value>,
    map_id: Option<i64>,
    notify: bool,
    cal: &EventCalendar,
    now: f64,
    only: Option<&HashSet<i64>>,
    measure: &MeasureRef<'_>,
) -> (Vec<Msg>, bool) {
    let before = flag_map(root, vals);
    let conds: Vec<Value> = quest::conditions(root).into_iter().cloned().collect();
    let mut changed: Vec<i64> = Vec::new();
    for c in &conds {
        let cid = int(c.get("id"));
        if !before
            .get(&cid.to_string())
            .is_some_and(|(active, _)| *active)
            || only.is_some_and(|o| !o.contains(&cid))
        {
            continue;
        }
        let inc = measure(c, kind, kw, map_id);
        if matches!(inc, Measure::Zero) || !during_event(c, cal, now) {
            continue;
        }
        let key = cid.to_string();
        let old = vals.get(&key).cloned().unwrap_or(json!(0));
        let candidate = match inc {
            Measure::Add(n) => {
                let total = int(Some(&old)) as f64 + n;
                if total.fract() == 0.0 {
                    json!(total as i64)
                } else {
                    json!(total)
                }
            }
            Measure::Set(n) => json!(n),
            Measure::Zero => old.clone(),
        };
        let new = quest::cap(c, &candidate);
        if new == old {
            continue;
        }
        vals.insert(key, new);
        p.mark_dirty();
        changed.push(cid);
    }
    if changed.is_empty() {
        return (Vec::new(), false);
    }
    let after = flag_map(root, vals);
    let mut msgs = Vec::new();
    if notify {
        let ids: HashSet<i64> = changed.iter().copied().collect();
        for c in &conds {
            let cid = int(c.get("id"));
            let v = quest::cap(c, vals.get(&cid.to_string()).unwrap_or(&json!(0)));
            let moved = after.get(&cid.to_string()) != before.get(&cid.to_string());
            if ids.contains(&cid) {
                let ok = if FREQUENT.contains(&kind) {
                    let mut guard = LAST_SENT.lock().unwrap_or_else(|e| e.into_inner());
                    let map = guard.get_or_insert_with(std::collections::HashMap::new);
                    let key = (p as *const Profile as usize, cid);
                    let last = map.get(&key).copied().unwrap_or(0.0);
                    if now - last >= THROTTLE_SEC {
                        map.insert(key, now);
                        true
                    } else {
                        false
                    }
                } else {
                    true
                };
                if ok {
                    msgs.push(cond_update(cid, v.clone(), true, false));
                }
            }
            if moved {
                let (active, completed) = after
                    .get(&cid.to_string())
                    .copied()
                    .unwrap_or((false, false));
                msgs.push(cond_update(cid, v, active, completed));
            }
        }
    }
    let done = quest::evaluate(root, vals, true, &mut std::collections::HashMap::new());
    let woke: HashSet<i64> = conds
        .iter()
        .filter(|c| {
            let id = int(c.get("id")).to_string();
            after.get(&id).is_some_and(|(a, _)| *a) && !before.get(&id).is_some_and(|(a, _)| *a)
        })
        .map(|c| int(c.get("id")))
        .collect();
    if !woke.is_empty() && !done {
        let mut state: Vec<(&str, Map<String, Value>)> = vec![(
            "level",
            [(
                "value".to_string(),
                p.d["pilot"].get("level").cloned().unwrap_or(json!(1)),
            )]
            .into_iter()
            .collect(),
        )];
        if let Some(map) = map_id {
            state.push((
                "map",
                [("map".to_string(), json!(map))].into_iter().collect(),
            ));
        }
        for (k, w) in state {
            let (more, d) = advance_with(
                p,
                root,
                vals,
                k,
                &w,
                map_id,
                notify,
                cal,
                now,
                Some(&woke),
                measure,
            );
            msgs.extend(more);
            if d {
                return (msgs, true);
            }
        }
    }
    (msgs, done)
}

/// `with_state`: a copy of the definition with the conditions' states and values.
pub fn with_state(definition: &Value, vals: &Map<String, Value>, completed: bool) -> Value {
    quest::with_state(definition, vals, completed)
}
