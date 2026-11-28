//! Autopilot (OpenOrbit's `autopilot.py`): the assistant's settings JSON, its per-map selections and the info/save
//! requests. The settings are kept as the client's own JSON in `profile.autopilot.setting`, with the selections
//! (aliens and boxes) extracted per map.

use crate::bundles::Msg;
use lo_core::GameData;
use lo_core::pyjson;
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

const NPC_LIST: &str = "NPCSelectedList";
const BOX_LIST: &str = "CollectSelectedList";
const LIMIT: usize = 8000;
const STOP: i64 = 1;

pub struct Autopilot {
    pub premium_sec: i64,
    pub range_ratio: f64,
}

impl Autopilot {
    pub fn load(data: &GameData) -> Result<Autopilot, String> {
        let d = data
            .raw("new_systems.json")
            .map_err(|e| format!("new_systems.json: {e}"))?;
        let a = &d["autopilot"];
        Ok(Autopilot {
            premium_sec: a["premium_sec"].as_i64().unwrap_or(0),
            range_ratio: a["range_ratio"].as_f64().unwrap_or(1.0),
        })
    }

    /// `Autopilot.__init__`: the record and the session's STOP state.
    pub fn open(p: &mut Profile) {
        if !p.d["autopilot"].is_object() {
            p.d["autopilot"] = json!({"setting": "", "state": STOP, "start": 0});
        }
        p.d["autopilot"]["state"] = json!(STOP);
    }

    fn text(p: &Profile) -> String {
        p.d["autopilot"]
            .get("setting")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn parse(text: &str) -> Value {
        if text.is_empty() {
            return json!({});
        }
        serde_json::from_str(text).unwrap_or(Value::Null)
    }

    fn maps_of(v: &Value) -> Map<String, Value> {
        v.as_object()
            .map(|o| {
                o.iter()
                    .filter(|(_, x)| x.is_array())
                    .map(|(k, x)| (k.clone(), x.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn npc_name(e: &Value) -> Option<String> {
        e.as_object()
            .and_then(|o| o.get("Name"))
            .and_then(Value::as_str)
            .map(str::to_string)
    }

    fn box_name(e: &Value) -> Option<String> {
        e.as_str().filter(|s| !s.is_empty()).map(str::to_string)
    }

    /// `merge`: the saved settings' selections applied to the map-independent choice.
    fn merge(p: &mut Profile, old: &Value, new: &Value) {
        if !p.d["autopilot"]["choice"].is_object() {
            p.d["autopilot"]["choice"] = json!({"npc": [], "box": [], "npc_map": {}});
        }
        for (field, key, store) in [(NPC_LIST, true, "npc"), (BOX_LIST, false, "box")] {
            let before = Self::maps_of(&old[field]);
            for (mid, items) in Self::maps_of(&new[field]) {
                let prev: BTreeSet<Option<String>> = before
                    .get(&mid)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|e| {
                        if key {
                            Self::npc_name(e)
                        } else {
                            Self::box_name(e)
                        }
                    })
                    .collect();
                let now: BTreeSet<Option<String>> = items
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| {
                        if key {
                            Self::npc_name(e)
                        } else {
                            Self::box_name(e)
                        }
                    })
                    .collect();
                let gone: BTreeSet<Option<String>> = prev.difference(&now).cloned().collect();
                if !gone.is_empty() {
                    let kept: Vec<Value> = p.d["autopilot"]["choice"][store]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|e| {
                            let k = if key {
                                Self::npc_name(e)
                            } else {
                                Self::box_name(e)
                            };
                            !gone.contains(&k)
                        })
                        .cloned()
                        .collect();
                    p.d["autopilot"]["choice"][store] = Value::Array(kept);
                }
                let have: BTreeSet<Option<String>> = p.d["autopilot"]["choice"][store]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| {
                        if key {
                            Self::npc_name(e)
                        } else {
                            Self::box_name(e)
                        }
                    })
                    .collect();
                let mut have = have;
                for e in items.as_array().into_iter().flatten() {
                    let k = if key {
                        Self::npc_name(e)
                    } else {
                        Self::box_name(e)
                    };
                    if k.is_none() || prev.contains(&k) {
                        continue;
                    }
                    if !have.contains(&k) {
                        if let Some(a) = p.d["autopilot"]["choice"][store].as_array_mut() {
                            a.push(e.clone());
                        }
                        have.insert(k.clone());
                    }
                    if key {
                        let name = k.unwrap_or_default();
                        let maps = p.d["autopilot"]["choice"]["npc_map"]
                            .as_object_mut()
                            .expect("npc_map")
                            .entry(name)
                            .or_insert_with(|| json!([]));
                        if let Some(a) = maps.as_array_mut()
                            && !a.iter().any(|m| m.as_str() == Some(mid.as_str()))
                        {
                            a.push(json!(mid));
                        }
                    }
                }
            }
        }
        p.mark_dirty();
    }

    fn selection(p: &mut Profile) {
        if p.d["autopilot"]["choice"].is_object() {
            return;
        }
        p.d["autopilot"]["choice"] = json!({"npc": [], "box": [], "npc_map": {}});
        let text = Self::text(p);
        let old = Self::parse(&text);
        let old = if old.is_object() { old } else { json!({}) };
        Self::merge(p, &json!({}), &old);
    }

    /// `omega_maps`: the current map and every map's alien names.
    pub fn omega_maps(
        cfg: &Value,
        world: &crate::world::World,
    ) -> (i64, BTreeMap<String, BTreeSet<String>>) {
        let map_id = world.map_id;
        let types = &cfg["types"];
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (k, v) in cfg["maps"].as_object().into_iter().flatten() {
            if !k.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let set: BTreeSet<String> = v["npc"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| {
                    let tip = r.get("tip")?.as_str()?;
                    types.get(tip)?.get("name")?.as_str().map(str::to_string)
                })
                .collect();
            out.insert(k.clone(), set);
        }
        let mut here: BTreeSet<String> = out.get(&map_id.to_string()).cloned().unwrap_or_default();
        for n in world.npcs.values() {
            if n.alive
                && let Some(name) = n.d.get("name").and_then(Value::as_str)
            {
                here.insert(name.to_string());
            }
        }
        out.insert(map_id.to_string(), here);
        (map_id, out)
    }

    /// `info_json`: the settings with a selection list under each map's key.
    pub fn info_json(
        p: &mut Profile,
        cur: Option<i64>,
        names: &BTreeMap<String, BTreeSet<String>>,
    ) -> String {
        Self::selection(p);
        let text = Self::text(p);
        let npc_len = p.d["autopilot"]["choice"]["npc"]
            .as_array()
            .map_or(0, Vec::len);
        let box_len = p.d["autopilot"]["choice"]["box"]
            .as_array()
            .map_or(0, Vec::len);
        if text.is_empty() && npc_len == 0 && box_len == 0 {
            return String::new();
        }
        let parsed = Self::parse(&text);
        let mut base = if parsed.is_object() {
            parsed.as_object().cloned().unwrap_or_default()
        } else {
            Map::new()
        };
        let npc_map = p.d["autopilot"]["choice"]["npc_map"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        let mine: BTreeSet<String> = npc_map
            .values()
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let mut rest: BTreeSet<String> = names.keys().cloned().collect();
        for f in [NPC_LIST, BOX_LIST] {
            rest.extend(
                Self::maps_of(base.get(f).unwrap_or(&Value::Null))
                    .keys()
                    .cloned(),
            );
        }
        let cur_s = cur.map(|c| c.to_string());
        let mut order: Vec<String> = Vec::new();
        if let Some(c) = &cur_s {
            order.push(c.clone());
        }
        let mut mine_sorted: Vec<String> = mine
            .iter()
            .filter(|m| Some(*m) != cur_s.as_ref())
            .cloned()
            .collect();
        mine_sorted.sort_by_key(|a: &String| num_key(a));
        order.extend(mine_sorted);
        let mut rest_sorted: Vec<String> = rest
            .iter()
            .filter(|m| !mine.contains(*m) && Some(*m) != cur_s.as_ref())
            .cloned()
            .collect();
        rest_sorted.sort_by_key(|a: &String| num_key(a));
        order.extend(rest_sorted);
        let mut npcs_map = Map::new();
        let mut boxes_map = Map::new();
        base.insert(NPC_LIST.to_string(), Value::Object(npcs_map.clone()));
        base.insert(BOX_LIST.to_string(), Value::Object(boxes_map.clone()));
        let mut size = pyjson::dumps_compact(&Value::Object(base.clone())).len();
        let box_list = p.d["autopilot"]["choice"]["box"].clone();
        let box_cost = pyjson::dumps_compact(&box_list).len();
        for mid in order {
            let mut seen: BTreeSet<String> = names.get(&mid).cloned().unwrap_or_default();
            for (name, maps) in &npc_map {
                if maps
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|m| m.as_str() == Some(mid.as_str()))
                {
                    seen.insert(name.clone());
                }
            }
            let row: Vec<Value> = p.d["autopilot"]["choice"]["npc"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| Self::npc_name(e).is_some_and(|n| seen.contains(&n)))
                .cloned()
                .collect();
            let cost = pyjson::dumps_compact(&Value::Array(row.clone())).len()
                + box_cost
                + 2 * mid.len()
                + 8;
            if size + cost > LIMIT && Some(&mid) != cur_s.as_ref() {
                continue;
            }
            npcs_map.insert(mid.clone(), Value::Array(row));
            boxes_map.insert(mid.clone(), box_list.clone());
            size += cost;
        }
        base.insert(NPC_LIST.to_string(), Value::Object(npcs_map));
        base.insert(BOX_LIST.to_string(), Value::Object(boxes_map));
        pyjson::dumps_compact(&Value::Object(base))
    }

    /// `info_cmd`: `AutopilotInfoCommand`.
    pub fn info_cmd(&self, cfg: &Value, world: &crate::world::World, p: &mut Profile) -> Msg {
        let (cur, names) = Self::omega_maps(cfg, world);
        let text = Self::info_json(p, Some(cur), &names);
        if text != Self::text(p) {
            p.d["autopilot"]["setting"] = json!(text);
            p.mark_dirty();
        }
        let base = cfg["combat"]["laser_range"].as_f64().unwrap_or(0.0);
        (
            "AutopilotInfoCommand".to_string(),
            json!({
                "remainingSeconds": self.premium_sec,
                "laserRange": (base * self.range_ratio) as i64,
                "result": true,
                "autopilotInfos": text,
            }),
        )
    }

    /// `AutopilotInfoSaveRequest`.
    pub fn save(&self, p: &mut Profile, f: &Value, log: &dyn Fn(&str)) -> Msg {
        let text = f
            .get("autopilotInfos")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let parsed = serde_json::from_str::<Value>(&text);
        let ok = parsed.is_ok();
        if let Ok(new) = parsed {
            Self::selection(p);
            let old = Self::parse(&Self::text(p));
            let old = if old.is_object() { old } else { json!({}) };
            let empty = json!({});
            Self::merge(p, &old, if new.is_object() { &new } else { &empty });
            p.d["autopilot"]["setting"] = json!(text);
            p.mark_dirty();
        }
        log(&format!(
            "   autopilot settings {} ({} characters)",
            if ok { "saved" } else { "invalid" },
            text.chars().count()
        ));
        (
            "AutopilotInfoSaveCommand".to_string(),
            json!({"result": ok}),
        )
    }
}

/// `_num`: numeric map keys first, then the others.
fn num_key(k: &str) -> (i64, i64, String) {
    match k.parse::<i64>() {
        Ok(n) => (0, n, String::new()),
        Err(_) => (1, 0, k.to_string()),
    }
}
