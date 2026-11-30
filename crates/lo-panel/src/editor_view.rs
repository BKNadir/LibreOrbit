//! `panel.py`'s `/api/editor`: the character editor's view (`save_editor.appearance`), built from the ported bricks
//! (profile, shop capacities, P.E.T., stats, pilot points, rng pools).

use crate::{saves_api, settings_api};
use lo_core::Layout;
use lo_core::pyrandom::Random;
use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::editor::{rng_kind, rng_pool, rng_record, stats};
use lo_game::items::ItemData;
use lo_game::map_links::MapLinks;
use lo_game::pet;
use lo_game::ranks::Ranks;
use lo_game::ship_module::ShipModules;
use lo_game::shop::Shop;
use lo_game::skill_tree::SkillTree;
use lo_game::stats::{capacity, ship_row, stats as ship_stats};
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::sync::Arc;

const SLOTS: [&str; 10] = [
    "laser",
    "rocket",
    "generators",
    "extra",
    "upgrades",
    "QuantumFluidCore",
    "cannon",
    "cannonShield",
    "drive",
    "lens",
];
const PET_SLOTS: [&str; 6] = [
    "lasers",
    "generators",
    "gears",
    "protocols",
    "visual",
    "heat",
];

fn num(v: Option<&Value>) -> f64 {
    v.and_then(|x| x.as_f64()).unwrap_or(0.0)
}
fn int(v: Option<&Value>) -> i64 {
    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
        .unwrap_or(0)
}

fn heat_slot_ok(loot: &str) -> bool {
    matches!(
        lo_game::shop::pet_slot_for(loot),
        Some("lasers") | Some("generators")
    )
}

/// `shop.drone_ok`: lasers, shield generators and the drone extras (slot CPUs and the trade drone left out).
fn drone_ok(data: &GameData, items: &ItemData, loot: &str) -> bool {
    if loot.starts_with("equipment_weapon_laser_")
        || loot.starts_with("equipment_generator_shield_")
    {
        return true;
    }
    if !loot.starts_with("equipment_extra_") {
        return false;
    }
    let client = data.raw("client_items.json").unwrap_or(Value::Null);
    let e = &client["items"][loot];
    e.get("equippable")
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some("DRONE")))
        && e.get("type").and_then(Value::as_str) != Some("MERCHANT_DRONE")
        && lo_game::extras::slot_bonus_of(items, &[loot.to_string()]) == 0.0
}

/// `_item`: id, lootId, P.E.T. level (gear/protocol), upgrade level and random attributes.
fn item(data: &GameData, items: &ItemData, p: &Profile, iid: i64) -> Option<Value> {
    let loot = p.d["items"].get(iid.to_string())?.as_str()?;
    let mut out = Map::new();
    out.insert("id".into(), json!(iid));
    out.insert("lootId".into(), json!(loot));
    if items.e["pet"]["gears"].get(loot).is_some()
        || items.e["pet"]["protocols"].get(loot).is_some()
    {
        let lv =
            p.d.get("item_level")
                .and_then(|m| m.get(iid.to_string()))
                .map_or(1, |v| int(Some(v)));
        out.insert("level".into(), json!(lv));
    }
    let up =
        p.d.get("upgrade_level")
            .and_then(|m| m.get(iid.to_string()))
            .map_or(0, |v| int(Some(v)));
    if up != 0 {
        out.insert("upgrade".into(), json!(up));
    }
    if let Some(r) = rng_record(data, p, iid, loot) {
        out.insert("rng".into(), r);
    }
    Some(Value::Object(out))
}

fn maximum(items: &ItemData, loot: &str) -> usize {
    lo_game::upgrades::max_level(items, loot)
}

/// `/api/editor` (`appearance`).
pub fn view(layout: &Layout, slot: &str) -> Result<Value, String> {
    if !saves_api::slots(layout).iter().any(|s| s == slot) {
        return Err("Save not found.".into());
    }
    let vals = settings_api::game_values(layout);
    let settings = Settings::fixed(lo_core::settings::Values::clean(&vals));
    let world = saves_api::world_of(layout, slot);
    let world_file = (world != "standard")
        .then(|| layout.save.join("worlds").join(format!("{world}.json")))
        .filter(|p| p.is_file());
    let data = GameData::new(layout.data.clone(), world_file);
    let items = ItemData::load(&data)?;
    let modules = ShipModules::load(&data)?;
    let shop = Shop::load(&data)?;
    let skills = SkillTree::load(&data)?;
    let ranks = Ranks::load(&data)?;
    let links = MapLinks::load(&data)?;
    let cal = lo_game::event_calendar::EventCalendar::load(
        &data,
        Arc::new(Settings::fixed(lo_core::settings::Values::clean(&vals))),
    )?;
    let seed = data.raw("defaults/login.json").unwrap_or(Value::Null);
    let path = layout.slot_dir(slot).join("profile.json");
    let mut p = Profile::load(&path, &seed, &settings).map_err(|e| e.to_string())?;
    let now = lo_core::pytime::now();
    let levels = data.load("levels.json").map_err(|e| e.to_string())?["levels"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| vec![json!([1, 0])]);
    let pl = p.d["pilot"].clone();
    let lv = pl.get("level").map_or(1, |v| int(Some(v)));
    let next = levels
        .iter()
        .find(|r| r.get(0).map(|l| int(Some(l))) == Some(lv + 1))
        .and_then(|r| r.get(1))
        .cloned()
        .unwrap_or(Value::Null);
    let base = levels
        .iter()
        .find(|r| r.get(0).map(|l| int(Some(l))) == Some(lv))
        .and_then(|r| r.get(1))
        .cloned()
        .unwrap_or(json!(0));
    let fleet: i64 = pl.get("factionId").map_or(0, |v| int(Some(v)));
    let k = p.d.get("position").cloned().unwrap_or_else(|| json!({}));
    let map_id = k.get("mapId").map_or(0, |v| int(Some(v)));
    let pilot = json!({
        "name": pl.get("userName"), "company": pl.get("factionId"), "level": lv,
        "ep": pl.get("ep").cloned().unwrap_or(json!(0)), "level_base": base,
        "next_level": next, "max_level": levels.last().and_then(|r| r.get(0)).cloned().unwrap_or(json!(1)),
        "honor": pl.get("honourPoints").cloned().unwrap_or(json!(0)),
        "credits": pl.get("credits").cloned().unwrap_or(json!(0)),
        "uridium": pl.get("uridium").cloned().unwrap_or(json!(0)),
        "premium": p.d["pilot"].get("premium").is_some_and(lo_core::settings::truthy),
        "clan": pl.get("clanTag").cloned().unwrap_or_else(|| json!("")),
        "rank": p.d.get("rank").and_then(|r| r.get("rank")).cloned().unwrap_or(Value::Null),
        "bank": p.d.get("bank").cloned().unwrap_or(json!(0)),
        "play_sec": int(p.d.get("play_sec")), "created": p.d.get("created"),
        "skill_points": p.d.get("skills").and_then(|s| s.get("points")).cloned().unwrap_or(json!(0)),
    });
    let ship_d = p.d.get("ship").cloned().unwrap_or_else(|| json!({}));
    let state = json!({
        "hp": int(ship_d.get("hitPoints")), "max_hp": ship_d.get("hitMax").cloned().unwrap_or(json!(0)),
        "shield": int(ship_d.get("shield")), "shield_max": ship_d.get("shieldMax").cloned().unwrap_or(json!(0)),
        "map": map_id, "map_name": links.name(map_id),
        "main_map": links.name(lo_game::extra_portals::home_map(Some(fleet))),
        "cargo": p.cargo_used(), "cargo_max": ship_d.get("cargoSpaceMax").cloned().unwrap_or(json!(0)),
    });
    let places = p.item_places();
    let mut rng = Random::new(1);
    let mut ships: Vec<Value> = Vec::new();
    let sids: Vec<String> = p.d["ships"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k.clone())
        .collect();
    for sid in &sids {
        let g = p.d["ships"][sid].clone();
        let slots: Vec<&str> = SLOTS
            .into_iter()
            .filter(|s| capacity(&items, &modules, &mut p, s, Some(sid), None, None) > 0)
            .collect();
        let mut configs = Map::new();
        let mut drones = Map::new();
        let mut pet_cfg = Map::new();
        let mut cids: Vec<String> = g["configs"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect();
        cids.sort();
        let pet_owned = pet::owned(&p);
        for cid in &cids {
            let cfg = p.config(Some(cid), Some(sid));
            let mut slots_out = Map::new();
            for y in &slots {
                let ids = cfg
                    .get(*y)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let list: Vec<Value> = ids
                    .iter()
                    .filter_map(|i| item(&data, &items, &p, int(Some(i))))
                    .collect();
                slots_out.insert(
                    (*y).to_string(),
                    json!({"capacity": capacity(&items, &modules, &mut p, y, Some(sid), Some(cid), None),
                           "items": list}),
                );
            }
            configs.insert(cid.clone(), Value::Object(slots_out));
            let dcfg = p.drone_config(Some(cid), Some(sid));
            let mut per = Map::new();
            for x in p.d["drones"].as_array().into_iter().flatten() {
                let uid = int(x.get("uid"));
                let ids = dcfg
                    .get(uid.to_string().as_str())
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let list: Vec<Value> = ids
                    .iter()
                    .filter_map(|i| item(&data, &items, &p, int(Some(i))))
                    .collect();
                per.insert(
                    uid.to_string(),
                    json!({
                        "items": list,
                        "design": p.drone_design_iid(x, "design", Some(cid), Some(sid))
                            .and_then(|i| item(&data, &items, &p, i)).unwrap_or(Value::Null),
                        "appearance": p.drone_design_iid(x, "visual", Some(cid), Some(sid))
                            .and_then(|i| item(&data, &items, &p, i)).unwrap_or(Value::Null),
                    }),
                );
            }
            drones.insert(cid.clone(), Value::Object(per));
            if pet_owned {
                let pc = g["pet_config"]
                    .get(cid)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let mut slots_pet = Map::new();
                for y in PET_SLOTS {
                    let ids = pc
                        .get(y)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let list: Vec<Value> = ids
                        .iter()
                        .filter_map(|i| item(&data, &items, &p, int(Some(i))))
                        .collect();
                    slots_pet.insert(
                        y.to_string(),
                        json!({"capacity": pet::open_slots(&items, &mut p, y), "items": list}),
                    );
                }
                pet_cfg.insert(cid.clone(), Value::Object(slots_pet));
            }
        }
        let row = ship_row(&items, &p, Some(sid));
        let st = ship_stats(
            &items,
            &modules,
            &skills,
            &settings,
            &mut p,
            &mut rng,
            Some(sid),
            now,
            Some(&cal),
        );
        let damage: i64 = p
            .loadout(Some(sid), None)
            .into_iter()
            .find(|(s, _)| *s == "laser")
            .map(|(_, loots)| {
                loots
                    .iter()
                    .map(|l| int(items.e["lasers"].get(l).and_then(|x| x.get("damage"))))
                    .sum()
            })
            .unwrap_or(0);
        ships.push(json!({
            "id": sid, "lootId": g.get("lootId"), "design": g.get("design").cloned().unwrap_or(Value::Null),
            "appearance": p.ship_look(Some(sid)),
            "active": p.d["active_ship"].as_str() == Some(sid.as_str()),
            "favorite": g.get("favorite").is_some_and(lo_core::settings::truthy),
            "active_config": g.get("active_config").map(|v| v.to_string()).unwrap_or_else(|| "1".into()),
            "slots": slots, "configs": configs, "drones": drones,
            "pet": if pet_owned { Value::Object(pet_cfg) } else { Value::Null },
            "designs": shop.designs(&p, Some(sid)),
            "position": g.get("position").cloned().unwrap_or(Value::Null),
            "registered": g.get("saved_config").is_some_and(lo_core::settings::truthy),
            "value": {"hp": st.hp_max.map_or_else(|| row.get("hp").cloned().unwrap_or(json!(0)), |v| json!(v)),
                      "shield": st.shield_max, "speed": st.display,
                      "cargo": row.get("cargo").cloned().unwrap_or(json!(0)), "damage": damage,
                      "laser": st.lasers},
        }));
    }
    ships.sort_by_key(|x| {
        (
            x["active"] != Value::Bool(true),
            x["favorite"] != Value::Bool(true),
            x["id"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0),
        )
    });
    let targets = |l: &str| -> Vec<&'static str> {
        let mut out = Vec::new();
        if lo_game::shop::slot_of(l).is_some() {
            out.push("ship");
        }
        if drone_ok(&data, &items, l) || items.e["drone_designs"].get(l).is_some() {
            out.push("drone");
        }
        if lo_game::shop::pet_slot_for(l).is_some() {
            out.push("pet");
        }
        out
    };
    let mut inventory = Vec::new();
    for (i, l) in p.d["items"].as_object().into_iter().flatten() {
        let loot = l.as_str().unwrap_or("");
        if loot.starts_with("ship_")
            || (loot.starts_with("drone_") && items.e["drone_designs"].get(loot).is_none())
        {
            continue;
        }
        let iid = i.parse::<i64>().unwrap_or(0);
        let place = places.get(&iid);
        let t = targets(loot);
        if place.is_some() && t.is_empty() {
            continue;
        }
        let Some(mut e) = item(&data, &items, &p, iid) else {
            continue;
        };
        let slot = lo_game::shop::slot_of(loot)
            .or_else(|| lo_game::shop::pet_slot_for(loot))
            .unwrap_or(if items.e["drone_designs"].get(loot).is_some() {
                "_design"
            } else {
                "other"
            });
        if let Some(m) = e.as_object_mut() {
            m.insert("targets".into(), json!(t));
            m.insert("slot".into(), json!(slot));
            m.insert("pet_slot".into(), json!(lo_game::shop::pet_slot_for(loot)));
            m.insert("heat".into(), json!(heat_slot_ok(loot)));
            m.insert("maximum".into(), json!(maximum(&items, loot)));
            m.insert("ship".into(), place.map_or(Value::Null, |(s, _)| json!(s)));
            m.insert(
                "configs".into(),
                json!(place.map_or(Vec::new(), |(_, c)| c.iter().cloned().collect::<Vec<_>>())),
            );
        }
        inventory.push(e);
    }
    for g in ships.iter_mut() {
        if let Some(cfgs) = g.get_mut("configs").and_then(Value::as_object_mut) {
            for c in cfgs.values_mut() {
                for slot in c.as_object_mut().into_iter().flatten().map(|(_, v)| v) {
                    for e in slot["items"].as_array_mut().into_iter().flatten() {
                        if let Some(id) = e.get("id").and_then(Value::as_i64) {
                            let loot = p.d["items"]
                                .get(id.to_string())
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            e["maximum"] = json!(maximum(&items, &loot));
                        }
                    }
                }
            }
        }
    }
    let drones: Vec<Value> = p.d["drones"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let loot = x.get("lootId").and_then(Value::as_str).unwrap_or("");
            let info = items.e["drones"].get(loot).cloned().unwrap_or_else(|| json!({}));
            json!({"id": x.get("uid"), "lootId": loot, "level": x.get("level").map_or(1, |v| int(Some(v))),
                   "points": x.get("points").cloned().unwrap_or(json!(0)),
                   "upgrade": int(x.get("upgrade")),
                   "max_upgrade": if maximum(&items, loot) as i64 != 0 { maximum(&items, loot) } else { 16 },
                   "capacity": info.get("slot").map_or(1, |v| int(Some(v))),
                   "single": info.get("single").is_some_and(lo_core::settings::truthy)})
        })
        .collect();
    let petd = p.d.get("pet").cloned().filter(|v| v.is_object());
    let pet_out = petd.map(|d| {
        let cap = json!({
            "name": d.get("name"), "level": d.get("level").cloned().unwrap_or(json!(0)),
            "ep": d.get("ep").cloned().unwrap_or(json!(0)), "fuel": int(d.get("fuel")),
            "max_fuel": items.e["pet"]["max_fuel"],
            "max_level": items.e["pet"]["levels"].as_array().map_or(0, Vec::len) as i64 - 1,
            "destroyed": d.get("destroyed").is_some_and(lo_core::settings::truthy),
            "slot": PET_SLOTS.iter().map(|s| ((*s).to_string(), json!(pet::open_slots(&items, &mut p, s)))).collect::<Map<String, Value>>(),
            "max_slots": items.e["pet"]["max_slots"],
            "heat": pet::heat_lv(&items, &mut p, now),
        });
        cap
    });
    let ammo: Vec<Value> =
        p.d.get("ammunition")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(l, n)| (l.clone(), n.clone()))
            .collect::<std::collections::BTreeMap<_, _>>()
            .into_iter()
            .map(|(l, n)| {
                let kind = if l.starts_with("ammunition_laser_") {
                    "laser"
                } else if l.starts_with("ammunition_rocketlauncher_") {
                    "rocket_launcher"
                } else if l.starts_with("ammunition_rocket_") {
                    "rocket"
                } else if l.starts_with("ammunition_mine_") {
                    "mine"
                } else if l.starts_with("ammunition_specialammo_") {
                    "special"
                } else {
                    "other"
                };
                json!([l, int(Some(&n)), kind])
            })
            .collect();
    let minerals: Map<String, Value> =
        p.d.get("ores")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|m| {
                (
                    int(m.get("oreType").and_then(|t| t.get("typeValue"))).to_string(),
                    m.get("count").cloned().unwrap_or(json!(0)),
                )
            })
            .collect();
    let mut kinds: Vec<(i64, String, Value)> = items.e["ores"]["kinds"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(t, loot)| {
            (
                t.parse::<i64>().unwrap_or(0),
                t.clone(),
                json!([t.parse::<i64>().unwrap_or(0), loot, int(minerals.get(t))]),
            )
        })
        .collect();
    kinds.sort_by_key(|(t, _, _)| *t);
    let ores: Vec<Value> = kinds.into_iter().map(|(_, _, v)| v).collect();
    let sources: Vec<Value> =
        p.d.get("other_items")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, n)| n.is_number())
            .map(|(_, _)| ())
            .count()
            .eq(&0)
            .then(Vec::new)
            .unwrap_or_else(|| {
                p.d["other_items"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, n)| n.is_number())
                    .map(|(l, n)| json!([l, int(Some(n))]))
                    .collect()
            });
    let boosters: Vec<Value> =
        p.d.get("boosters")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(l, b)| (l.clone(), b.clone()))
            .collect::<std::collections::BTreeMap<_, _>>()
            .into_iter()
            .map(|(l, b)| {
                json!([
                    l,
                    int(Some(&json!(
                        (num(b.get("end_time")) - now).max(0.0) + num(b.get("remaining"))
                    )))
                ])
            })
            .collect();
    let quests = p.d.get("quests").cloned().unwrap_or_else(|| json!({}));
    let rights: Map<String, Value> = {
        let mut uniq: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for l in p.d["items"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, v)| v)
        {
            if let Some(s) = l.as_str() {
                uniq.insert(s.to_string());
            }
        }
        let mut m = Map::new();
        for l in uniq {
            if let Some(right) = items.e["extras"].get(&l).and_then(|x| x.get("right")) {
                let used =
                    p.d.get("extra_uses")
                        .and_then(|u| u.get(&l))
                        .map_or(0, |v| int(Some(v)));
                let count = p.d["items"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, v)| v.as_str() == Some(l.as_str()))
                    .count() as i64;
                let r = int(Some(right));
                m.insert(l, json!([if used != 0 { used } else { r * count }, r]));
            }
        }
        m
    };
    let mut pools = Map::new();
    {
        let mut uniq: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for l in p.d["items"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, v)| v)
        {
            if let Some(s) = l.as_str() {
                uniq.insert(s.to_string());
            }
        }
        for l in uniq {
            if rng_kind(&data, &l).is_some()
                && let Some(pool) = rng_pool(&data, &l)
            {
                pools.insert(l, pool);
            }
        }
    }
    let mut all_ships: Vec<String> = items.e["ships"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k.clone())
        .collect();
    all_ships.sort();
    let mut p2 = p;
    let stats_view = stats(&ranks, &data, &mut p2, now);
    let cap = vals.get("skill_points_max").map_or(50, |v| int(Some(v)));
    let points = skills.pilot_points(&mut p2, Some(cap));
    Ok(json!({
        "pilot": pilot, "state": state, "ships": ships, "active_ship": p2.d["active_ship"],
        "drones": drones, "max_drones": items.e["max_drones"],
        "drone_levels": items.e["drone_levels"].as_array().into_iter().flatten()
            .map(|x| x.get("points").cloned().unwrap_or(json!(0))).collect::<Vec<_>>(),
        "pet": pet_out.unwrap_or(Value::Null), "pet_slots": PET_SLOTS,
        "inventory": inventory, "ammunition": ammo, "ores": ores, "sources": sources,
        "boosters": boosters, "quests": {"active": quests.get("active").and_then(Value::as_object).map_or(0, Map::len),
                                          "done": quests.get("done").and_then(Value::as_array).map_or(0, Vec::len)},
        "rights": rights, "pools": pools, "all_ships": all_ships,
        "stats": stats_view, "pilot_points": points,
    }))
}
