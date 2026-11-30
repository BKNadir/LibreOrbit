//! `panel.py`'s save slots: the list and summaries, the active save, name and note, copy, delete (to the trash,
//! recoverable), undo and emptying the trash. A new save, the character editor, export/import and backups come next.

use lo_core::Layout;
use lo_core::pytime;
use lo_data::GameData;
use lo_game::bundles::Templates;
use lo_game::map_links::MapLinks;
use lo_save::Profile;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const COMPANIES: [(i64, &str); 3] = [(1, "MMO"), (2, "EIC"), (3, "VRU")];

fn valid_id(slot: &str) -> bool {
    !slot.is_empty()
        && slot.len() <= 40
        && slot
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn exists(layout: &Layout, slot: &str) -> bool {
    valid_id(slot) && layout.slot_dir(slot).join("profile.json").is_file()
}

pub fn slots(layout: &Layout) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(layout.slots())
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|s| exists(layout, s))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// `active`: the configured save if it exists, otherwise the first one.
pub fn active(layout: &Layout) -> Option<String> {
    let s = layout
        .panel_config()
        .get("active_save")
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(s) = s.filter(|s| exists(layout, s)) {
        return Some(s);
    }
    slots(layout).into_iter().next()
}

fn meta(layout: &Layout, slot: &str) -> Map<String, Value> {
    std::fs::read_to_string(layout.slot_dir(slot).join("slot.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn set_meta(layout: &Layout, slot: &str, values: &[(&str, Value)]) -> Value {
    let mut m = meta(layout, slot);
    for (k, v) in values {
        m.insert((*k).to_string(), v.clone());
    }
    let path = layout.slot_dir(slot).join("slot.json");
    let _ = std::fs::write(
        &path,
        serde_json::to_string(&Value::Object(m.clone())).unwrap_or_else(|_| "{}".into()),
    );
    Value::Object(m)
}

fn now_text() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    time_text(now)
}

fn time_text(secs: f64) -> String {
    pytime::localtime(secs as i64)
        .map(|t| t.at.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

fn mtime_text(p: &Path) -> Option<(String, u64, i64)> {
    let m = std::fs::metadata(p).ok()?;
    let secs = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    Some((time_text(secs), m.len(), secs as i64))
}

fn ship_name(type_id: Option<&str>) -> String {
    let s = type_id
        .unwrap_or("")
        .strip_prefix("ship_")
        .unwrap_or(type_id.unwrap_or(""));
    let text: Vec<String> = s
        .split('_')
        .map(|w| {
            w.split('-')
                .map(|p| {
                    let mut c = p.chars();
                    match c.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    let text = text.join(" ");
    if text.is_empty() { "?".into() } else { text }
}

fn levels(layout: &Layout) -> Vec<(i64, f64)> {
    std::fs::read_to_string(layout.data.join("levels.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["levels"].as_array().cloned())
        .map(|a| {
            a.iter()
                .filter_map(|r| Some((r.get(0)?.as_i64()?, r.get(1)?.as_f64()?)))
                .collect()
        })
        .unwrap_or_else(|| vec![(1, 0.0)])
}

fn level_bounds(table: &[(i64, f64)], level: i64) -> (f64, Option<f64>) {
    let get = |l: i64| table.iter().find(|(lv, _)| *lv == l).map(|(_, ep)| *ep);
    (get(level).unwrap_or(0.0), get(level + 1))
}

/// The map's name (`map_links.name`): the id/name lines of `spacemap-config.xml`.
fn map_names(layout: &Layout) -> std::collections::HashMap<i64, String> {
    static CACHE: OnceLock<
        std::sync::Mutex<
            std::collections::HashMap<PathBuf, std::collections::HashMap<i64, String>>,
        >,
    > = OnceLock::new();
    let path = layout.data.join("spacemap-config.xml");
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(names) = guard.get(&path) {
        return names.clone();
    }
    let mut names = std::collections::HashMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        let re = Regex::new(r"(?m)^\s*(\d+)\s+(\d-\d|\d-BL|BL-\d)\s*$").expect("regex");
        for c in re.captures_iter(&text) {
            names.insert(c[1].parse().unwrap_or(0), c[2].to_string());
        }
        for (m, n) in [(94, "5-4"), (42, "???"), (200, "LoW")] {
            names.entry(m).or_insert_with(|| n.to_string());
        }
    }
    guard.insert(path, names.clone());
    names
}

fn map_name(names: &std::collections::HashMap<i64, String>, id: i64) -> String {
    names.get(&id).cloned().unwrap_or_else(|| id.to_string())
}

fn backup_count(layout: &Layout, slot: &str) -> usize {
    let dir = layout.slot_dir(slot).join("backups");
    let re = Regex::new(r"(auto|manual|before)_\d{8}_\d{6}(_\d+)?\.json").expect("regex");
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.file_name().to_str().is_some_and(|n| re.is_match(n)))
                .count()
        })
        .unwrap_or(0)
}

/// `profile_summary`.
fn summary_fields(
    d: &Value,
    table: &[(i64, f64)],
    names: &std::collections::HashMap<i64, String>,
) -> Value {
    let pilot = d.get("pilot").unwrap_or(&Value::Null);
    let ship = d.get("ship").unwrap_or(&Value::Null);
    let pos = d.get("position").unwrap_or(&Value::Null);
    let level = pilot.get("level").and_then(Value::as_i64).unwrap_or(1);
    let (base, next) = level_bounds(table, level);
    let company = pilot
        .get("factionId")
        .and_then(Value::as_i64)
        .and_then(|f| COMPANIES.iter().find(|(c, _)| *c == f).map(|(_, n)| *n));
    let ship_id = ship.get("typeId").and_then(Value::as_str);
    json!({
        "ship_appearance": ship.get("typeId").cloned().unwrap_or(Value::Null),
        "level_base": base as i64,
        "next_level": next.map(|n| n as i64),
        "drone_count": d.get("drones").and_then(Value::as_array).map_or(0, Vec::len),
        "pet": d.get("pet").and_then(|p| p.get("name")).cloned().unwrap_or(Value::Null),
        "premium": pilot.get("premium").is_some_and(lo_core::settings::truthy),
        "pilot": pilot.get("userName").and_then(Value::as_str).unwrap_or("?"),
        "company": company.unwrap_or("?"),
        "company_id": pilot.get("factionId").cloned().unwrap_or(Value::Null),
        "level": level,
        "ep": pilot.get("ep").and_then(Value::as_i64).unwrap_or(0),
        "honor": pilot.get("honourPoints").and_then(Value::as_i64).unwrap_or(0),
        "credits": pilot.get("credits").and_then(Value::as_i64).unwrap_or(0),
        "uridium": pilot.get("uridium").and_then(Value::as_i64).unwrap_or(0),
        "ship": ship_name(ship_id),
        "map": map_name(names, pos.get("mapId").and_then(Value::as_i64).unwrap_or(0)),
        "play_sec": d.get("play_sec").and_then(Value::as_i64).unwrap_or(0),
        "created": d.get("created").cloned().unwrap_or(Value::Null),
        "hp": ship.get("hitPoints").cloned().unwrap_or(Value::Null),
        "max_hp": ship.get("hitMax").cloned().unwrap_or(Value::Null),
        "clan": pilot.get("clanTag").and_then(Value::as_str).unwrap_or(""),
        "ship_count": d.get("ships").and_then(Value::as_object).map_or(1, Map::len).max(1),
    })
}

fn draft_valid(layout: &Layout, slot: &str) -> bool {
    let draft = layout.slot_dir(slot).join("edit_base.json");
    if !draft.is_file() {
        return false;
    }
    let profile = layout.slot_dir(slot).join("profile.json");
    let Ok(m) = std::fs::metadata(&profile) else {
        return false;
    };
    let Some(modified) = m.modified().ok() else {
        return false;
    };
    let Some(secs) = modified.duration_since(std::time::UNIX_EPOCH).ok() else {
        return false;
    };
    meta(layout, slot).get("edit_base").and_then(Value::as_i64)
        == Some((secs.as_secs_f64() * 1e9) as i64)
}

fn admin(layout: &Layout, slot: &str) -> bool {
    std::fs::read_to_string(layout.slot_dir(slot).join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("admin_mode").and_then(Value::as_bool))
        .unwrap_or(false)
}

fn summary(layout: &Layout, slot: &str) -> Value {
    let profile = layout.slot_dir(slot).join("profile.json");
    let table = levels(layout);
    let names = map_names(layout);
    let mut out = match std::fs::read_to_string(&profile)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(|v| v.is_object())
    {
        Some(d) => summary_fields(&d, &table, &names),
        None => json!({"pilot": "?", "corrupt": true}),
    };
    let m = meta(layout, slot);
    let corrupt = out.get("corrupt").and_then(Value::as_bool).unwrap_or(false);
    let (last_save, size) = mtime_text(&profile).map_or((String::new(), 0), |(t, s, _)| (t, s));
    if let Some(map) = out.as_object_mut() {
        map.insert("corrupt".into(), json!(corrupt));
        map.insert("id".into(), json!(slot));
        map.insert(
            "name".into(),
            json!(m.get("name").and_then(Value::as_str).unwrap_or(slot)),
        );
        map.insert(
            "not_".into(),
            json!(m.get("not").and_then(Value::as_str).unwrap_or("")),
        );
        map.insert(
            "save_created".into(),
            m.get("created").cloned().unwrap_or(Value::Null),
        );
        map.insert(
            "last_played".into(),
            m.get("last_played").cloned().unwrap_or(Value::Null),
        );
        map.insert("last_save".into(), json!(last_save));
        map.insert("size".into(), json!(size));
        map.insert("backup_count".into(), json!(backup_count(layout, slot)));
        map.insert(
            "active".into(),
            json!(Some(slot.to_string()) == active(layout)),
        );
        map.insert("in_use".into(), json!(false));
        map.insert(
            "world".into(),
            json!(m.get("world").and_then(Value::as_str).unwrap_or("standard")),
        );
        map.insert("draft".into(), json!(draft_valid(layout, slot)));
        map.insert("admin".into(), json!(admin(layout, slot)));
    }
    out
}

/// `SAV.list`: the summaries, the active save first, then the most recently played.
pub fn list(layout: &Layout) -> Vec<Value> {
    let mut out: Vec<Value> = slots(layout).iter().map(|s| summary(layout, s)).collect();
    out.sort_by(|a, b| {
        let key = |v: &Value| {
            let act = !v.get("active").and_then(Value::as_bool).unwrap_or(false);
            let played = v
                .get("last_played")
                .and_then(Value::as_str)
                .map(|s| {
                    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
                        .map(|d| d.and_utc().timestamp())
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            let name = v
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            (act, -played, name)
        };
        key(a).cmp(&key(b))
    });
    out
}

/// The trash entries (`SAV.deleted`).
pub fn deleted(layout: &Layout) -> Vec<Value> {
    let re = Regex::new(r"([a-z0-9_]+)_(\d{8})_(\d{6})").expect("regex");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(layout.trash()) else {
        return out;
    };
    let mut names: Vec<String> = rd
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    let table = levels(layout);
    let names_map = map_names(layout);
    for name in names {
        let Some(c) = re.captures(&name) else {
            continue;
        };
        let dir = layout.trash().join(&name);
        if !dir.join("profile.json").is_file() {
            continue;
        }
        let m = std::fs::read_to_string(dir.join("slot.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let pr = std::fs::read_to_string(dir.join("profile.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .map(|d| summary_fields(&d, &table, &names_map))
            .unwrap_or_else(|| json!({"pilot": "?"}));
        let stamp = format!("{}{}", &c[2], &c[3]);
        let deletion = chrono::NaiveDateTime::parse_from_str(&stamp, "%Y%m%d%H%M%S")
            .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        out.push(json!({
            "file": name,
            "name": m.get("name").and_then(Value::as_str).unwrap_or(&c[1]),
            "pilot": pr.get("pilot").cloned().unwrap_or(Value::Null),
            "level": pr.get("level").cloned().unwrap_or(Value::Null),
            "deletion": deletion,
        }));
    }
    out
}

/// `/api/saves`.
pub fn page(layout: &Layout) -> Value {
    let companies: Map<String, Value> = COMPANIES
        .iter()
        .map(|(c, n)| (c.to_string(), json!(n)))
        .collect();
    json!({"entries": list(layout), "active": active(layout),
           "trash": deleted(layout), "companies": companies})
}

/// `slugify`: a folder id from a name.
fn slugify(name: &str) -> String {
    let tr: Vec<char> = "çğıöşüÇĞİÖŞÜâîû".chars().collect();
    let to: Vec<char> = "cgiosuCGIOSUaiu".chars().collect();
    let mut s: String = name
        .chars()
        .map(|c| tr.iter().position(|x| *x == c).map(|i| to[i]).unwrap_or(c))
        .collect::<String>()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').chars().take(32).collect::<String>();
    let reserved = ["con", "prn", "aux", "nul"].iter().any(|r| *r == s)
        || Regex::new(r"^(com|lpt)\d$").expect("regex").is_match(&s);
    if reserved {
        format!("{s}_save")
    } else if s.is_empty() {
        "record".into()
    } else {
        s
    }
}

fn new_id(layout: &Layout, name: &str) -> String {
    let base = slugify(name);
    let mut id = base.clone();
    let mut k = 2;
    while layout.slot_dir(&id).exists() {
        let head: String = base.chars().take(28).collect();
        id = format!("{head}_{k}");
        k += 1;
    }
    id
}

fn template_json(layout: &Layout, name: &str) -> Value {
    layout
        .template(name)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}))
}

fn home_map(company: i64) -> i64 {
    match company {
        1 => 1,
        2 => 5,
        3 => 9,
        _ => 5,
    }
}

fn level_ep(layout: &Layout, level: i64) -> (i64, i64) {
    let table = levels(layout);
    let first = table.first().map(|(l, _)| *l).unwrap_or(1);
    let last = table.last().map(|(l, _)| *l).unwrap_or(50);
    let lv = level.max(first).min(last);
    (
        lv,
        table
            .iter()
            .find(|(l, _)| *l == lv)
            .map(|(_, ep)| *ep as i64)
            .unwrap_or(0),
    )
}

fn pilot_ok(name: &str) -> bool {
    let chars: Vec<char> = name.chars().collect();
    (3..=20).contains(&chars.len())
        && chars.iter().all(|c| {
            c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '[' | ']' | '(' | ')')
        })
}

fn number(body: &Value, key: &str) -> Result<Option<i64>, String> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|f| Some(f as i64))
            .ok_or_else(|| "Starting values must be numbers.".to_string()),
    }
}

/// `/api/saves/new`: a new profile from the login seed (`profile_tool.py new`).
pub fn create(layout: &Layout, body: &Value) -> Result<Value, String> {
    let label = body
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let pilot = body
        .get("pilot")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if label.is_empty() {
        return Err("Give the save a name.".into());
    }
    if !pilot_ok(pilot) {
        return Err(
            "The pilot name must be 3-20 characters (letters, digits, spaces, - _ . [ ] ( ) )."
                .into(),
        );
    }
    let company = body
        .get("company")
        .and_then(Value::as_i64)
        .filter(|c| COMPANIES.iter().any(|(x, _)| x == c))
        .ok_or_else(|| "Choose a company (MMO, EIC or VRU).".to_string())?;
    let credits = number(body, "credits")?.map(|v| v.clamp(0, 1_000_000_000_000));
    let uridium = number(body, "uridium")?.map(|v| v.clamp(0, 1_000_000_000_000));
    let level = number(body, "level")?.map(|v| v.clamp(1, 50));
    let honor = number(body, "honor")?.map(|v| v.clamp(0, 1_000_000_000_000));
    let laser = number(body, "laser")?.map(|v| v.clamp(0, 1_000_000_000));
    let rocket = number(body, "rocket")?.map(|v| v.clamp(0, 1_000_000_000));
    let progressive = body
        .get("progressive")
        .is_some_and(lo_core::settings::truthy);
    let campaign = body.get("campaign").is_some_and(lo_core::settings::truthy);
    let id = new_id(layout, label);
    let dir = layout.slot_dir(&id);
    std::fs::create_dir_all(dir.join("backups")).map_err(|e| e.to_string())?;
    let entry = template_json(layout, "login.json");
    let seed = entry.get("seed").cloned().unwrap_or(Value::Null);
    let path = dir.join("profile.json");
    let mut p = Profile::load(&path, &seed, &lo_core::settings::Settings::unbound())
        .map_err(|e| format!("{e:?}"))?;
    let mid = home_map(company);
    let station = (|| {
        let data = GameData::new(layout.data.clone(), None);
        let links = MapLinks::load(&data).ok()?;
        let templates = Templates::new(
            entry.clone(),
            template_json(layout, "maps.json"),
            template_json(layout, "responses.json"),
            &links,
        );
        let st = templates.station(&links, mid, Some(company))?;
        Some((
            st.get("posX").and_then(Value::as_f64).unwrap_or(0.0),
            st.get("posY").and_then(Value::as_f64).unwrap_or(0.0),
        ))
    })();
    {
        let d = p.d.as_object_mut().expect("profile");
        let pilot_d = d
            .get_mut("pilot")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| "profile".to_string())?;
        pilot_d.insert("userName".into(), json!(pilot));
        pilot_d.insert("factionId".into(), json!(company));
        if let Some(v) = credits {
            pilot_d.insert("credits".into(), json!(v));
        }
        if let Some(v) = uridium {
            pilot_d.insert("uridium".into(), json!(v));
        }
        if let Some(v) = level {
            let (lv, ep) = level_ep(layout, v);
            pilot_d.insert("level".into(), json!(lv));
            pilot_d.insert("ep".into(), json!(ep));
        }
        if let Some(v) = honor {
            pilot_d.insert("honourPoints".into(), json!(v));
        }
        let ammo = d
            .entry("ammunition")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| "profile".to_string())?;
        if let Some(v) = laser {
            ammo.insert("ammunition_laser_lcb-10".into(), json!(v));
        }
        if let Some(v) = rocket {
            ammo.insert("ammunition_rocket_r-310".into(), json!(v));
        }
        if let Some((x, y)) = station {
            d.insert(
                "position".into(),
                json!({"mapId": mid, "x": x as i64, "y": y as i64}),
            );
        }
        d.insert("created".into(), json!(now_text()));
        if progressive {
            d.insert("progressive".into(), json!(true));
        }
        if campaign {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            d.insert("campaign".into(), json!(now));
        }
    }
    p.save(true).map_err(|e| format!("{e:?}"))?;
    let meta = json!({"name": label, "created": now_text(), "not": ""});
    let _ = std::fs::write(
        dir.join("slot.json"),
        serde_json::to_string(&meta).unwrap_or_default(),
    );
    if let Some(src) = body.get("settings_source").and_then(Value::as_str)
        && exists(layout, src)
    {
        let from = layout.settings_path(Some(src));
        if from.is_file() {
            let _ = std::fs::copy(&from, dir.join("settings.json"));
        }
    }
    if body.get("set_active").is_none_or(lo_core::settings::truthy) {
        let mut cfg = layout.panel_config();
        cfg.insert("active_save".into(), json!(id));
        let _ = std::fs::write(
            layout.panel_file(),
            serde_json::to_string(&Value::Object(cfg)).unwrap_or_default(),
        );
    }
    Ok(json!({"id": id}))
}

/// `/api/saves/active`.
pub fn set_active(layout: &Layout, body: &Value) -> Result<Value, String> {
    let Some(slot) = body.get("id").and_then(Value::as_str) else {
        return Err("Save not found.".into());
    };
    if !exists(layout, slot) {
        return Err("Save not found.".into());
    }
    let mut cfg = layout.panel_config();
    cfg.insert("active_save".into(), json!(slot));
    let path = layout.panel_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(
        &path,
        serde_json::to_string(&Value::Object(cfg)).unwrap_or_default(),
    );
    Ok(json!({"id": slot}))
}

/// `/api/saves/rename`.
pub fn rename(layout: &Layout, body: &Value) -> Result<Value, String> {
    let slot = body.get("id").and_then(Value::as_str).unwrap_or("");
    let label = body
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if label.is_empty() {
        return Err("The name cannot be empty.".into());
    }
    if !valid_id(slot) || !layout.slot_dir(slot).is_dir() {
        return Err("Invalid save id.".into());
    }
    let name: String = label.chars().take(60).collect();
    Ok(set_meta(layout, slot, &[("name", json!(name))]))
}

/// `/api/saves/note`.
pub fn set_note(layout: &Layout, body: &Value) -> Result<Value, String> {
    let slot = body.get("id").and_then(Value::as_str).unwrap_or("");
    if !valid_id(slot) || !layout.slot_dir(slot).is_dir() {
        return Err("Invalid save id.".into());
    }
    let text: String = body
        .get("note")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(500)
        .collect();
    Ok(set_meta(layout, slot, &[("not", json!(text))]))
}

/// `/api/saves/copy`.
pub fn duplicate(layout: &Layout, body: &Value) -> Result<Value, String> {
    let slot = body.get("id").and_then(Value::as_str).unwrap_or("");
    if !exists(layout, slot) {
        return Err("Save not found.".into());
    }
    let src = layout.slot_dir(slot);
    let given = body
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = if given.is_empty() {
        format!(
            "{} (copy)",
            meta(layout, slot)
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(slot)
        )
    } else {
        given.to_string()
    };
    let id = new_id(layout, &label);
    let dst = layout.slot_dir(&id);
    let _ = std::fs::create_dir_all(dst.join("backups"));
    for f in ["profile.json", "web_settings.json", "settings.json"] {
        if src.join(f).is_file() {
            let _ = std::fs::copy(src.join(f), dst.join(f));
        }
    }
    let mut m = Map::new();
    m.insert("name".into(), json!(label));
    m.insert("created".into(), json!(now_text()));
    m.insert(
        "not".into(),
        json!(format!(
            "Copied from: {}",
            meta(layout, slot)
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(slot)
        )),
    );
    if let Some(w) = meta(layout, slot).get("world") {
        m.insert("world".into(), w.clone());
    }
    let _ = std::fs::write(
        dst.join("slot.json"),
        serde_json::to_string(&Value::Object(m)).unwrap_or_default(),
    );
    Ok(json!({"id": id}))
}

/// `/api/saves/delete`: to the trash, recoverable.
pub fn delete(layout: &Layout, body: &Value) -> Result<Value, String> {
    let slot = body.get("id").and_then(Value::as_str).unwrap_or("");
    if !valid_id(slot) || !layout.slot_dir(slot).exists() {
        return Err("Invalid save id.".into());
    }
    let _ = std::fs::create_dir_all(layout.trash());
    let stamp = pytime::localtime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    )
    .map(|t| t.at.format("%Y%m%d_%H%M%S").to_string())
    .unwrap_or_default();
    let name = format!("{}_{}", slot, stamp);
    let dst = layout.trash().join(&name);
    if std::fs::rename(layout.slot_dir(slot), &dst).is_err() {
        return Err("The save folder is in use by another program; close it and try again.".into());
    }
    let mut cfg = layout.panel_config();
    if cfg.get("active_save").and_then(Value::as_str) == Some(slot) {
        let rest = slots(layout);
        cfg.insert(
            "active_save".into(),
            rest.first().map_or(Value::Null, |s| json!(s)),
        );
        let _ = std::fs::write(
            layout.panel_file(),
            serde_json::to_string(&Value::Object(cfg)).unwrap_or_default(),
        );
    }
    Ok(json!({"file": name}))
}

fn trash_dir(layout: &Layout, name: &str) -> Option<PathBuf> {
    let re = Regex::new(r"([a-z0-9_]+)_(\d{8})_(\d{6})").expect("regex");
    if !re.is_match(name) {
        return None;
    }
    let p = layout.trash().join(name);
    p.is_dir().then_some(p)
}

/// `/api/saves/undo`.
pub fn undelete(layout: &Layout, body: &Value) -> Result<Value, String> {
    let name = body.get("file").and_then(Value::as_str).unwrap_or("");
    let Some(src) = trash_dir(layout, name) else {
        return Err("Save not found.".into());
    };
    let base = Regex::new(r"_\d{8}_\d{6}$")
        .expect("regex")
        .replace(name, "");
    let id = new_id(layout, &base);
    if std::fs::rename(&src, layout.slot_dir(&id)).is_err() {
        return Err("The save could not be restored.".into());
    }
    Ok(json!({"id": id}))
}

/// `/api/saves/empty_trash`.
pub fn empty_trash(layout: &Layout, body: &Value) -> Result<Value, String> {
    let names: Vec<String> = match body.get("file").and_then(Value::as_str) {
        Some(name) => vec![name.to_string()],
        None => deleted(layout)
            .iter()
            .filter_map(|e| e.get("file").and_then(Value::as_str).map(str::to_string))
            .collect(),
    };
    let mut n = 0;
    for name in &names {
        if let Some(dir) = trash_dir(layout, name)
            && std::fs::remove_dir_all(dir).is_ok()
        {
            n += 1;
        }
    }
    Ok(json!({"deleted": n}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_folder_id() {
        assert_eq!(slugify("My Save"), "my_save");
        assert_eq!(slugify("Ça va"), "ca_va");
        assert_eq!(slugify("con"), "con_save");
        assert_eq!(slugify(""), "record");
    }

    #[test]
    fn the_level_bounds_come_from_the_table() {
        let t = vec![(1, 0.0), (2, 1_000.0), (3, 2_000.0)];
        assert_eq!(level_bounds(&t, 2), (1_000.0, Some(2_000.0)));
        assert_eq!(level_bounds(&t, 3), (2_000.0, None));
    }
}
