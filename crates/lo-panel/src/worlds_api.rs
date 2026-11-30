//! `panel.py`'s `/api/worlds` and `/api/world`: the World Editor's store (`worlds.py`) — the standard world (with the
//! draft's patches) and the custom worlds in `save/worlds/`. The editor's writes and sections come next.

use lo_core::Layout;
use serde_json::{Map, Value, json};

pub const STANDARD: &str = "standard";
const COVERS: [&str; 8] = [
    "standard", "nebula", "crimson", "ice", "mining", "crystal", "toxic", "void",
];
const SECTIONS: [(&str, &[(&str, &str)]); 9] = [
    (
        "maps",
        &[
            ("npc.json", "/maps/"),
            ("map_layout.json", "/maps/"),
            ("items.json", "/ores/"),
        ],
    ),
    ("alien_spawns", &[("npc.json", "/types/")]),
    (
        "quests",
        &[
            ("quests.json", "/quests/"),
            ("quest_extras.json", "/quests/"),
        ],
    ),
    ("shop", &[("shop", "/products/")]),
    ("auction", &[("social.json", "/auction/")]),
    (
        "boxes",
        &[("npc.json", "/bonus_box"), ("boxes.json", "/boxes/")],
    ),
    ("gates", &[("gates.json", "/gates/")]),
    ("events", &[("events.json", "/events/")]),
    (
        "economy",
        &[("levels.json", "/levels"), ("ranks.json", "/")],
    ),
];

fn folder(layout: &Layout) -> std::path::PathBuf {
    layout.save.join("worlds")
}

fn valid(did: &str) -> bool {
    !did.is_empty()
        && did.len() <= 40
        && did
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn read_file(p: &std::path::Path) -> Option<Map<String, Value>> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
}

fn patches(layout: &Layout, did: &str) -> Map<String, Value> {
    if did == STANDARD {
        return read_file(&folder(layout).join("_draft.json"))
            .and_then(|d| d.get("patches").and_then(Value::as_object).cloned())
            .unwrap_or_default();
    }
    read_file(&folder(layout).join(format!("{did}.json")))
        .and_then(|d| d.get("patches").and_then(Value::as_object).cloned())
        .unwrap_or_default()
}

fn counts(patches: &Map<String, Value>) -> Map<String, Value> {
    let mut out: Map<String, Value> = SECTIONS
        .iter()
        .map(|(k, _)| ((*k).to_string(), json!(0)))
        .collect();
    for (file, rows) in patches {
        let Some(rows) = rows.as_object() else {
            continue;
        };
        for route in rows.keys() {
            for (section, prefixes) in SECTIONS {
                if prefixes
                    .iter()
                    .any(|(f, p)| f == file && route.starts_with(p))
                {
                    let n = out[section].as_i64().unwrap_or(0) + 1;
                    out.insert(section.to_string(), json!(n));
                    break;
                }
            }
        }
    }
    out
}

/// `world_users`: world id -> the saves that use it (the standard world when unset or missing).
fn world_users(layout: &Layout) -> std::collections::HashMap<String, Vec<Value>> {
    let mut out: std::collections::HashMap<String, Vec<Value>> = std::collections::HashMap::new();
    for e in crate::saves_api::list(layout) {
        let w = e.get("world").and_then(Value::as_str).unwrap_or(STANDARD);
        let world =
            if w == STANDARD || (valid(w) && folder(layout).join(format!("{w}.json")).is_file()) {
                w.to_string()
            } else {
                STANDARD.to_string()
            };
        out.entry(world).or_default().push(json!({
            "id": e["id"], "name": e["name"], "pilot": e["pilot"],
        }));
    }
    out
}

/// `summary`.
fn summary(layout: &Layout, did: &str) -> Result<Value, String> {
    let p = patches(layout, did);
    let users = world_users(layout);
    let mine = users.get(did).cloned().unwrap_or_default();
    if did == STANDARD {
        let n = counts(&p);
        let total: i64 = n.values().filter_map(Value::as_i64).sum();
        return Ok(json!({
            "id": STANDARD,
            "name": "Standard world",
            "description": "The game's own content. It can't be edited: save your changes as a new world.",
            "cover": "standard",
            "standard": true,
            "created": Value::Null,
            "update": Value::Null,
            "changes": total,
            "sections": n,
            "users": mine,
        }));
    }
    let d = read_file(&folder(layout).join(format!("{did}.json")))
        .ok_or_else(|| "World not found.".to_string())?;
    let n = counts(&p);
    let total: i64 = n.values().filter_map(Value::as_i64).sum();
    let cover = d
        .get("cover")
        .and_then(Value::as_str)
        .filter(|c| COVERS.contains(c))
        .unwrap_or("nebula");
    Ok(json!({
        "id": did,
        "name": d.get("name").and_then(Value::as_str).unwrap_or(did),
        "description": d.get("description").and_then(Value::as_str).unwrap_or(""),
        "cover": cover,
        "standard": false,
        "created": d.get("created").cloned().unwrap_or(Value::Null),
        "update": d.get("update").cloned().unwrap_or(Value::Null),
        "changes": total,
        "sections": n,
        "users": mine,
    }))
}

/// `entries`: the standard world first, then the custom ones by update time.
fn entries(layout: &Layout) -> Vec<Value> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(folder(layout)) {
        let mut custom: Vec<(String, Value)> = Vec::new();
        for e in rd.filter_map(Result::ok) {
            let Some(name) = e.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let Some(did) = name.strip_suffix(".json") else {
                continue;
            };
            if did.starts_with('_') || !valid(did) {
                continue;
            }
            if let Ok(v) = summary(layout, did) {
                let update = v
                    .get("update")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                custom.push((update, v));
            }
        }
        custom.sort_by(|a, b| b.0.cmp(&a.0));
        out.extend(custom.into_iter().map(|(_, v)| v));
    }
    if let Ok(std) = summary(layout, STANDARD) {
        out.insert(0, std);
    }
    out
}

/// `/api/worlds`.
pub fn worlds(layout: &Layout) -> Value {
    let saves: Vec<Value> = crate::saves_api::list(layout)
        .into_iter()
        .map(|s| {
            let w = s.get("world").and_then(Value::as_str).unwrap_or(STANDARD);
            let world = if w == STANDARD || valid(w) {
                w
            } else {
                STANDARD
            };
            json!({"id": s["id"], "name": s["name"], "pilot": s["pilot"], "company": s["company"],
                   "level": s["level"], "world": world, "active": s["active"]})
        })
        .collect();
    json!({"entries": entries(layout), "covers": COVERS, "server_running": false,
           "server_world": Value::Null, "saves": saves})
}

/// `/api/saves/world`: the save's default world (PLAY opens with it; the standard world clears it).
pub fn set_save_world(layout: &Layout, body: &Value) -> Result<Value, String> {
    let sid = body.get("id").and_then(Value::as_str).unwrap_or("");
    let did = body
        .get("world")
        .and_then(Value::as_str)
        .unwrap_or(STANDARD);
    if !crate::saves_api::slots(layout).iter().any(|s| s == sid) {
        return Err("Save not found.".into());
    }
    if did != STANDARD && !(valid(did) && folder(layout).join(format!("{did}.json")).is_file()) {
        return Err("World not found.".into());
    }
    let meta = layout.slot_dir(sid).join("slot.json");
    let mut m = read_file(&meta).unwrap_or_default();
    // `set_meta(world=None)` keeps the key with null for the standard world.
    m.insert(
        "world".into(),
        if did == STANDARD {
            Value::Null
        } else {
            json!(did)
        },
    );
    let _ = std::fs::write(
        &meta,
        serde_json::to_string(&Value::Object(m)).unwrap_or_default(),
    );
    Ok(worlds(layout))
}

fn escape(part: &str) -> String {
    part.replace('~', "~0").replace('/', "~1")
}

fn build_path(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|p| format!("/{}", escape(p)))
        .collect::<String>()
}

fn company(name: &str) -> &'static str {
    let c: Vec<char> = name.chars().collect();
    if c.len() == 3 && "123".contains(c[0]) && c[1] == '-' && c[2].is_ascii_digit() {
        match c[0] {
            '1' => "mmo",
            '2' => "eic",
            _ => "vru",
        }
    } else if name.starts_with("BL") {
        "bl"
    } else if name.starts_with("5-") {
        "pirate"
    } else if name.starts_with("4-") {
        "combat"
    } else {
        "other"
    }
}

/// The world's file (the standard world's draft, or the custom world), for `GameData`.
fn world_file(layout: &Layout, did: &str) -> Option<std::path::PathBuf> {
    let p = if did == STANDARD {
        folder(layout).join("_draft.json")
    } else {
        folder(layout).join(format!("{did}.json"))
    };
    p.is_file().then_some(p)
}

/// `/api/world/section?section=maps`: the maps of a world (`worlds.maps`).
pub fn section(layout: &Layout, query: &str) -> Result<Value, String> {
    let q = |k: &str| {
        query
            .split('&')
            .find_map(|p| p.strip_prefix(&format!("{k}=")))
            .map(str::to_string)
    };
    let did = q("world")
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| STANDARD.to_string());
    if did != STANDARD && !(valid(&did) && folder(layout).join(format!("{did}.json")).is_file()) {
        return Err("World not found.".into());
    }
    let section = q("section").unwrap_or_default();
    if section != "maps" {
        return Err("Unknown section.".into());
    }
    let file = world_file(layout, &did);
    let data = lo_data::GameData::new(layout.data.clone(), file.clone());
    let npc = data.load("npc.json").map_err(|e| e.to_string())?;
    let patches = patches(layout, &did);
    let npc_patch: std::collections::HashSet<String> = patches
        .get("npc.json")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let layout_patch: std::collections::HashSet<String> = patches
        .get("map_layout.json")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let ores: std::collections::HashSet<String> = patches
        .get("items.json")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let names = crate::saves_api::map_names(layout);
    let mut out = Vec::new();
    for (mid, m) in npc["maps"].as_object().into_iter().flatten() {
        let name = crate::saves_api::map_name(&names, mid.parse().unwrap_or(0));
        let base_npc = build_path(&["maps", mid, "npc"]);
        let base_bonus = build_path(&["maps", mid, "bonus_boxes"]);
        let base_layout = format!("~{}", build_path(&["maps", mid]));
        let base_ores = build_path(&["ores", "maps", &name]);
        let changed = npc_patch.contains(&base_npc)
            || npc_patch.contains(&base_bonus)
            || layout_patch.contains(&base_layout)
            || ores.contains(&base_ores);
        let list = m
            .get("npc")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let alien: i64 = list
            .iter()
            .map(|g| g.get("count").and_then(Value::as_i64).unwrap_or(0))
            .sum();
        out.push(json!({
            "id": mid, "name": name, "company": company(&name),
            "alien": alien, "type": list.len(),
            "bonus_boxes": m.get("bonus_boxes").and_then(Value::as_i64).unwrap_or(0),
            "changed": changed,
        }));
    }
    let order = |x: &Value| -> (i32, String) {
        let c = x["company"].as_str().unwrap_or("other");
        let r = match c {
            "mmo" => 0,
            "eic" => 1,
            "vru" => 2,
            "combat" => 3,
            "pirate" => 4,
            "bl" => 5,
            _ => 6,
        };
        (r, x["name"].as_str().unwrap_or("").to_string())
    };
    out.sort_by_key(order);
    Ok(json!({"maps": out}))
}

/// `/api/world/items`: the item picker's list (the client's items plus the currencies).
pub fn items(layout: &Layout) -> Value {
    let mut set: std::collections::BTreeSet<String> =
        std::fs::read_to_string(layout.data.join("client_items.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("items").and_then(Value::as_object).cloned())
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
    for c in [
        "currency_credits",
        "currency_uridium",
        "currency_honour",
        "currency_experience",
    ] {
        set.insert(c.to_string());
    }
    json!({"items": set.into_iter().collect::<Vec<_>>()})
}

/// `/api/world?world=`.
pub fn world(layout: &Layout, query: &str) -> Result<Value, String> {
    let did = query
        .split('&')
        .find_map(|p| p.strip_prefix("world="))
        .filter(|w| !w.is_empty())
        .unwrap_or(STANDARD)
        .to_string();
    if did != STANDARD && !(valid(&did) && folder(layout).join(format!("{did}.json")).is_file()) {
        return Err("World not found.".into());
    }
    let mut v = summary(layout, &did)?;
    if let Some(m) = v.as_object_mut() {
        m.insert("server_in_this_world".into(), json!(false));
        m.insert("restart_needed".into(), json!(false));
    }
    Ok(v)
}
