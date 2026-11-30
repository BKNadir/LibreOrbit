//! The character editor's statistics tab (`save_editor.stats`): the rank points, alien and player kills, deaths, gates
//! (completion and times), the best of the modes and the names that can be added.

use crate::ranks::{Ranks, counters};
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

fn int(v: Option<&Value>) -> i64 {
    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
        .unwrap_or(0)
}

fn name_of(r: &Ranks, table: &str, k: &str, fallback: String) -> String {
    r.r[table]
        .get(k)
        .and_then(|x| x.get("name"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
}

const SECONDARY: [&str; 12] = [
    "damage",
    "dmg_laser",
    "dmg_rockets",
    "dmg_npc",
    "dmg_pvp",
    "hitpoints",
    "shield",
    "speed",
    "evasion",
    "hitchance_laser",
    "hitchance_rocket",
    "shield_penetration",
];

fn pick_extreme(vals: &[Value], min: bool) -> Value {
    let mut best: Option<&Value> = None;
    for v in vals {
        let n = num(Some(v));
        match best {
            Some(b) if (min && n >= num(Some(b))) || (!min && n <= num(Some(b))) => {}
            _ => best = Some(v),
        }
    }
    best.cloned().unwrap_or(json!(0))
}

fn raw(data: &GameData, file: &str) -> Value {
    data.raw(file).unwrap_or(Value::Null)
}

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// `rng_kind`: `module` (unstable module), `pc` (particle cannon, breaker, driver, lens), `qfc`, or None.
pub fn rng_kind(data: &GameData, loot: &str) -> Option<&'static str> {
    let modules = raw(data, "ship_modules.json");
    if modules["modules"]
        .get(loot)
        .is_some_and(|m| m.get("unstable").is_some())
    {
        return Some("module");
    }
    if loot.starts_with("equipment_weapon_cannon_")
        || loot.starts_with("equipment_cannon_shield_")
        || loot.starts_with("equipment_weapon_drive_")
        || loot.starts_with("equipment_lens_")
    {
        return Some("pc");
    }
    if raw(data, "new_systems.json")["qfc"]["kinds"]
        .get(loot)
        .is_some()
    {
        return Some("qfc");
    }
    None
}

/// `rng_pool`: the options of the edit window — attributes, unit, value limit, uses limit, star limit.
pub fn rng_pool(data: &GameData, loot: &str) -> Option<Value> {
    match rng_kind(data, loot)? {
        "module" => {
            let modules = raw(data, "ship_modules.json");
            let u = &modules["modules"][loot]["unstable"];
            let caps = u["interval"]["caps"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let lower = u["interval"]
                .get("lowercase")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_else(|| caps.clone());
            Some(json!({
                "attribute": SECONDARY,
                "unit": "fraction",
                "max_attributes": 3,
                "right": u["restabilize"]["right"],
                "interval": [caps.first().cloned().unwrap_or(json!(0)), lower.get(1).cloned().unwrap_or(json!(0))],
                "preference": u.get("preference").cloned().unwrap_or_else(|| json!([])),
            }))
        }
        "pc" => {
            let pc = raw(data, "particle.json");
            if loot.starts_with("equipment_weapon_drive_") || loot.starts_with("equipment_lens_") {
                let mut names: Vec<String> = pc["attributes"]["drive"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| k)
                    .filter(|k| !k.starts_with('_'))
                    .cloned()
                    .collect();
                names.sort();
                let ranges: Vec<&Value> = pc["attributes"]["drive"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(k, _)| !k.starts_with('_'))
                    .map(|(_, v)| v)
                    .collect();
                let los: Vec<Value> = ranges.iter().filter_map(|v| v.get(0).cloned()).collect();
                let his: Vec<Value> = ranges.iter().filter_map(|v| v.get(1).cloned()).collect();
                let lo = pick_extreme(&los, true);
                let hi = pick_extreme(&his, false);
                return Some(json!({
                    "attribute": names, "unit": "percent",
                    "max_attributes": pc["lock"]["levels"].as_array().map_or(0, Vec::len),
                    "right": 0, "interval": [lo, hi],
                }));
            }
            let (row, table) = if let Some(r) = pc["cannons"].get(loot) {
                (r, "top")
            } else {
                (&pc["breakers"][loot], "breaker")
            };
            let element = row["element"].as_str().unwrap_or("");
            let tier = row["order"].as_i64().unwrap_or(0) as usize;
            let pool = pc["attributes"][table]
                .get(element)
                .cloned()
                .unwrap_or_else(|| json!({}));
            let mut names: Vec<String> = pool
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, _)| k.clone())
                .collect();
            names.sort();
            let ranges: Vec<&Value> = pool
                .as_object()
                .into_iter()
                .flatten()
                .map(|(_, v)| v)
                .collect();
            let los: Vec<Value> = ranges
                .iter()
                .filter_map(|v| v.get(tier).and_then(|r| r.get(0)).cloned())
                .collect();
            let his: Vec<Value> = ranges
                .iter()
                .filter_map(|v| v.get(tier).and_then(|r| r.get(1)).cloned())
                .collect();
            let lo = pick_extreme(&los, true);
            let hi = pick_extreme(&his, false);
            let right = pc["renewal"]["right"]
                .get(tier)
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let star = if pc["cannons"].get(loot).is_some() {
                pc["cannon_common"]["star"].as_array().map_or(0, Vec::len) as i64 - 1
            } else {
                0
            };
            Some(json!({
                "attribute": names, "unit": "percent", "max_attributes": pool.as_object().map_or(0, |m| m.len()),
                "right": right, "interval": [lo, hi], "star": star,
            }))
        }
        _ => {
            let q = raw(data, "new_systems.json")["qfc"].clone();
            let kind = loot.strip_prefix("equipment_core_").unwrap_or(loot);
            let kind = &kind[..kind.len().min(2)];
            let mut names: Vec<String> = q["initial_attributes"]
                .get(kind)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .chain(
                    q["extra_attribute"]
                        .get(kind)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten(),
                )
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            names.sort();
            names.dedup();
            let iv = q["kinds"][loot]["interval"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let lo = num(iv.first());
            let top = num(iv.get(1)) * num(q.get("max_multiplier"));
            Some(json!({
                "attribute": names, "unit": "percent",
                "interval": [lo, (top * 100.0).round() / 100.0],
                "max_attributes": q["max_attributes"], "max_level": q["max_level"],
            }))
        }
    }
}

/// `rng_record`: an instance's random attributes (if not drawn yet only the type).
pub fn rng_record(data: &GameData, p: &Profile, iid: i64, loot: &str) -> Option<Value> {
    let kind = rng_kind(data, loot)?;
    let key = match kind {
        "module" => "unstable",
        "pc" => "particle",
        _ => "qfc",
    };
    let mut out = serde_json::Map::new();
    out.insert("type".into(), json!(kind));
    if let Some(rec) = p.d.get(key).and_then(|m| m.get(iid.to_string())) {
        let attribute = rec
            .get("attribute")
            .or_else(|| rec.get("attributes"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        out.insert("attribute".into(), attribute);
        for k in ["right", "ships", "ship", "level", "star"] {
            if let Some(v) = rec.get(k).filter(|v| !v.is_null()) {
                out.insert(k.into(), v.clone());
            }
        }
    }
    Some(Value::Object(out))
}

/// `stats`: the editor's statistics tab.
pub fn stats(ranks: &Ranks, data: &GameData, p: &mut Profile, now: f64) -> Value {
    let c = counters(p).clone();
    let mut npc: Vec<(i64, Value)> = c["npc"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, n)| int(Some(n)) != 0)
        .map(|(k, n)| {
            let name = name_of(ranks, "npc_points", k, format!("#{k}"));
            let points = int(ranks.r["npc_points"].get(k).and_then(|x| x.get("points")));
            (int(Some(n)), json!([name, int(Some(n)), points, k]))
        })
        .collect();
    npc.sort_by_key(|(n, _)| -*n);
    let mut player: Vec<(i64, Value)> = c["player"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, n)| int(Some(n)) != 0)
        .map(|(k, n)| {
            let fallback = k.replace("ship_", "");
            let name = name_of(ranks, "ship_points", k, fallback);
            (int(Some(n)), json!([name, int(Some(n)), k]))
        })
        .collect();
    player.sort_by_key(|(n, _)| -*n);
    let gates_data = data.raw("gates.json").unwrap_or(Value::Null)["gates"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let roster =
        p.d.get("gates")
            .and_then(|g| g.get("gates"))
            .cloned()
            .unwrap_or_else(|| json!({}));
    let duration = p.d.get("gate_times").cloned().unwrap_or_else(|| json!({}));
    let mut gates = Vec::new();
    for (k, g) in &gates_data {
        let done = roster
            .get(k)
            .and_then(|r| r.get("done"))
            .map_or(0, |v| int(Some(v)));
        if done == 0 && duration.get(k).is_none() {
            continue;
        }
        let mut row = Map::new();
        row.insert("key".into(), json!(k));
        row.insert(
            "name".into(),
            g.get("name").cloned().unwrap_or_else(|| json!(k)),
        );
        row.insert("done".into(), json!(done));
        if let Some(extra) = duration.get(k).and_then(Value::as_object) {
            for (f, v) in extra {
                row.insert(f.clone(), v.clone());
            }
        }
        gates.push(Value::Object(row));
    }
    let pve = p.d.get("pve").cloned().unwrap_or_else(|| json!({}));
    let trip_max =
        p.d.get("mimesis")
            .and_then(|m| m.get("trips"))
            .and_then(Value::as_array)
            .and_then(|a| a.iter().map(|v| int(Some(v))).max())
            .unwrap_or(0);
    let mut npc_names: Vec<Value> = ranks.r["npc_points"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| json!([k, name_of(ranks, "npc_points", k, format!("#{k}"))]))
        .collect();
    npc_names.sort_by_key(|x| {
        x.get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    });
    let mut ship_names: Vec<Value> = ranks.r["ship_points"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| json!([k, name_of(ranks, "ship_points", k, k.clone())]))
        .collect();
    ship_names.sort_by_key(|x| {
        x.get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    });
    let gate_names: Vec<Value> = gates_data
        .iter()
        .map(|(k, g)| json!([k, g.get("name").cloned().unwrap_or_else(|| json!(k))]))
        .collect();
    json!({
        "points": ranks.breakdown(p, now),
        "npc": npc.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "player": player.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "death": {
            "enemy": c["death_by_enemy"], "radiation": c["death_by_radiation"], "other": c["death_other"],
        },
        "quest": c["quest"],
        "friendly": c["friendly"],
        "gates": gates,
        "modes": {
            "ebl": int(pve.get("ebl").and_then(|x| x.get("best"))),
            "labyrinth": int(p.d.get("labyrinth").and_then(|x| x.get("hunts"))),
            "mimesis": trip_max,
        },
        "play_sec": int(p.d.get("play_sec")),
        "phoenix": int(c.get("phoenix")),
        "npc_names": npc_names,
        "ship_names": ship_names,
        "gate_names": gate_names,
    })
}
