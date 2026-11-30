//! P.E.T. (OpenOrbit's `pet.py`). Ported so far: the login messages (the repair button when destroyed and the HEAT
//! gauge) and the heat cooling they read; the values are in `items.json` `pet`. Launch, gears, the escort in space and
//! the hangar come with the shop and the map simulation.

use crate::bundles::Msg;
use crate::items::ItemData;
use lo_core::settings::{Settings, truthy};
use lo_save::Profile;
use lo_save::hangar::num;
use serde_json::{Value, json};

/// `PetHeatUpdateCommand.heatState`: heating up, steady, cooling.
const HEATING: i64 = 0;
const STABLE: i64 = 1;
const COOLING: i64 = 2;

/// `Profile.premium` in OpenOrbit is a class attribute: every player is Premium (single-player rule, H72), so a P.E.T.
/// repair costs nothing.
fn premium() -> bool {
    true
}

fn pet(items: &ItemData) -> &Value {
    &items.e["pet"]
}

fn heat_rows(items: &ItemData) -> &[Value] {
    pet(items)["heat"]["levels"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// Whether the profile has a P.E.T. (`owned`).
pub fn owned(p: &Profile) -> bool {
    p.d.get("pet").is_some_and(truthy)
}

/// `rename`: a new P.E.T. name (`HangarShipRenamePetRequest`): 1-24 letters or digits, each rename its uridium price.
pub fn rename(
    items: &ItemData,
    shop: &crate::shop::Shop,
    settings: &Settings,
    p: &mut Profile,
    f: &Value,
    now: f64,
    log: &dyn Fn(&str),
) -> Vec<Msg> {
    let name = f["name"].as_str().unwrap_or("").trim().to_string();
    let price = settings.price(
        "service_price",
        pet(items)["rename_uridium"].as_i64().unwrap_or(0),
        Some("pet"),
    );
    let have = p.d["pilot"].get("uridium").and_then(num).unwrap_or(0.0) as i64;
    let err = if !owned(p) {
        None
    } else if name.is_empty() || name.chars().count() > 24 {
        Some("error_pet_name_length")
    } else if !name.chars().all(|c| c.is_alphanumeric()) {
        Some("error_pet_name_char")
    } else if have < price {
        Some("not_enough_uridium")
    } else {
        None
    };
    let ok = owned(p) && err.is_none();
    if ok {
        p.d["pilot"]["uridium"] = json!(have - price);
        p.d["pet"]["name"] = json!(name);
        p.mark_dirty();
        crate::ranks::money(p, "uridium", -price, "buy_SPECIAL", "", 0, Some(now));
        log(&format!("   P.E.T. name: {name} ({price} U)"));
    } else if let Some(e) = err {
        log(&format!("   P.E.T. rename failed: {name:?} ({e})"));
    }
    vec![(
        "HangarShipRenamePetCommand".to_string(),
        json!({
            "errorMessage": err.map_or(Value::Null, |e| shop.stack_msg(e)),
            "resultId": i64::from(ok),
            "newName": if ok { name } else { String::new() },
        }),
    )]
}

/// `unlock`: one more slot with uridium (`HangarShipUnlockSlotRequest`). Without a P.E.T. the prices are 0 and the
/// request is refused; the purchase itself needs the P.E.T.'s slot counts, which are not ported yet (`None` then).
pub fn unlock(
    items: &ItemData,
    settings: &Settings,
    p: &mut Profile,
    f: &Value,
    log: &dyn Fn(&str),
) -> Option<Vec<Msg>> {
    let slot = f["slotset"].as_str().unwrap_or("").to_lowercase();
    let reply = |items: &ItemData, p: &Profile, res: i64, err: Option<Value>| {
        let owned = owned(p);
        let price = |s: &str| {
            if !owned {
                return 0;
            }
            // only the profile's purchased slots are known here; the level's slots come with the P.E.T. port
            let prices = pet(items)["slot_prices"][s]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let n =
                p.d.get("pet")
                    .and_then(|pet| pet.get("slot"))
                    .and_then(|slots| slots.get(s))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
            prices
                .get(n.max(0) as usize)
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        (
            "HangarShipUnlockSlotCommand".to_string(),
            json!({
                "nextGearsSlotUridium": price("gears"),
                "nextLasersSlotUridium": price("lasers"),
                "errorMessage": err,
                "nextGeneratorSlotUridium": price("generators"),
                "nextProtocolsSlotUridium": price("protocols"),
                "nextHeatSlotUridium": price("heat"),
                "resultId": res,
            }),
        )
    };
    let known = pet(items)["slot_prices"].get(&slot).is_some();
    if !owned(p) || !known {
        log(&format!("   P.E.T. slot not unlocked: '{slot}'"));
        return Some(vec![reply(items, p, 0, None)]);
    }
    let open = |items: &ItemData, p: &Profile, slot: &str| -> i64 {
        if slot == "visual" {
            return 1;
        }
        let owned_slots =
            p.d.get("pet")
                .and_then(|pet| pet.get("slot"))
                .and_then(|s| s.get(slot))
                .and_then(Value::as_i64)
                .unwrap_or(0);
        if slot == "generators" {
            let worn = p.d["ships"]
                .as_object()
                .into_iter()
                .flatten()
                .flat_map(|(_, s)| {
                    s.get("pet_config")
                        .and_then(Value::as_object)
                        .into_iter()
                        .flatten()
                })
                .flat_map(|(_, c)| {
                    c.get("generators")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                })
                .map(|_| 1)
                .sum::<i64>();
            return owned_slots.max(worn);
        }
        let level =
            p.d.get("pet")
                .and_then(|pet| pet.get("level"))
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .max(0) as usize;
        let by_level = pet(items)["levels"]
            .get(level)
            .and_then(|r| r.get("slot"))
            .and_then(|s| s.get(slot))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        owned_slots.max(by_level)
    };
    let n = open(items, p, &slot);
    let prices = pet(items)["slot_prices"][&slot]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let max_slots = pet(items)["max_slots"][&slot].as_i64().unwrap_or(0);
    let price = if n < max_slots.min(prices.len() as i64) {
        settings_price(settings, &prices, n)
    } else {
        0
    };
    let have = p.d["pilot"].get("uridium").and_then(num).unwrap_or(0.0) as i64;
    if price <= 0 || have < price {
        log(&format!(
            "   P.E.T. slot not unlocked: {slot} (price {price}, uridium {have})"
        ));
        return Some(vec![reply(items, p, 0, None)]);
    }
    p.d["pilot"]["uridium"] = json!(have - price);
    let opened = open(items, p, &slot) + 1;
    if p.d
        .get("pet")
        .and_then(|pet| pet.get("slot"))
        .and_then(Value::as_object)
        .is_none()
    {
        p.d["pet"]["slot"] = json!({});
    }
    p.d["pet"]["slot"][&slot] = json!(opened);
    p.mark_dirty();
    crate::ranks::money(p, "uridium", -price, "buy_SPECIAL", "", 0, None);
    log(&format!(
        "   P.E.T. slot unlocked: {slot} {opened} ({price} U)"
    ));
    Some(vec![reply(items, p, 1, None)])
}

fn settings_price(settings: &Settings, prices: &[Value], n: i64) -> i64 {
    // `SET.price('service_price', prices[n], 'pet')`: the panel's service fees, at least 1
    let base = prices.get(n.max(0) as usize).and_then(num).unwrap_or(0.0) as i64;
    settings.price("service_price", base, Some("pet")).max(1)
}

/// `heat_level(points)`: the HEAT level, the largest threshold reached.
pub fn heat_level(rows: &[Value], points: f64) -> usize {
    rows.iter()
        .rposition(|r| points >= r["threshold"].as_f64().unwrap_or(0.0))
        .unwrap_or(0)
}

/// `heat_cap(points)`: the bar's maximum, the next threshold.
fn heat_cap(rows: &[Value], points: f64) -> f64 {
    if rows.is_empty() {
        return 0.0;
    }
    let next = (heat_level(rows, points) + 1).min(rows.len() - 1);
    rows[next]["threshold"].as_f64().unwrap_or(0.0)
}

/// The stored HEAT (`self.d.get('heat', 0)`).
fn stored_heat(p: &Profile) -> f64 {
    p.d["pet"].get("heat").and_then(num).unwrap_or(0.0)
}

/// `cool()`: cooling while inactive, once the level's delay ends (`heat_time` counts the time out of the game too).
/// `active`: the P.E.T. is in space (then only the clock is kept up to date).
pub fn cool(items: &ItemData, p: &mut Profile, now: f64, active: bool) {
    let Some(mut d) = p.d.get("pet").and_then(Value::as_object).cloned() else {
        return;
    };
    let mut t = d
        .get("heat_time")
        .and_then(num)
        .filter(|v| *v != 0.0)
        .unwrap_or(now);
    if active {
        d.insert("heat_time".into(), json!(now));
        p.d["pet"] = Value::Object(d);
        return;
    }
    let rate = pet(items)["heat"]["cooling_sec"].as_f64().unwrap_or(0.0);
    let rows = heat_rows(items);
    let before = d.get("heat").and_then(num).unwrap_or(0.0);
    while rate > 0.0 && !rows.is_empty() {
        let heat = d.get("heat").and_then(num).unwrap_or(0.0);
        if heat <= 0.0 || t >= now {
            break;
        }
        let start = d.get("heat_cooldown").and_then(num).unwrap_or(0.0);
        if start >= now {
            break;
        }
        t = t.max(start);
        let level = heat_level(rows, heat);
        let target = if level > 0 {
            (rows[level]["threshold"].as_f64().unwrap_or(0.0) - 1e-6).max(0.0)
        } else {
            0.0
        };
        let need = (heat - target) / rate;
        if t + need <= now {
            t += need;
            d.insert("heat".into(), json!(target));
            let cooldown = rows[heat_level(rows, target)]["cooldown_sec"]
                .as_f64()
                .unwrap_or(0.0);
            d.insert("heat_cooldown".into(), json!(t + cooldown));
        } else {
            d.insert("heat".into(), json!(heat - (now - t) * rate));
            t = now;
        }
    }
    d.insert("heat_time".into(), json!(now));
    let changed = d.get("heat").and_then(num).unwrap_or(0.0) != before;
    p.d["pet"] = Value::Object(d);
    if changed {
        p.mark_dirty();
    }
}

/// `heat()`: the current HEAT, cooled first.
pub fn heat(items: &ItemData, p: &mut Profile, now: f64) -> f64 {
    if !owned(p) {
        return 0.0;
    }
    cool(items, p, now, false);
    stored_heat(p)
}

/// `heat_state(now)`.
fn heat_state(items: &ItemData, p: &Profile, now: f64, active: bool) -> i64 {
    let heat = stored_heat(p);
    if active {
        let max = heat_rows(items)
            .last()
            .and_then(|r| r["threshold"].as_f64())
            .unwrap_or(0.0);
        return if heat < max { HEATING } else { STABLE };
    }
    let cooldown = p.d["pet"].get("heat_cooldown").and_then(num).unwrap_or(0.0);
    if heat > 0.0 && now >= cooldown {
        COOLING
    } else {
        STABLE
    }
}

/// Python's `round(x, 2)` as a float.
fn py_round2(x: f64) -> f64 {
    format!("{x:.2}").parse::<f64>().unwrap_or(x)
}

/// `heat_msg()`: the HEAT gauge of the P.E.T. window (sent even when inactive).
pub fn heat_msg(items: &ItemData, p: &mut Profile, now: f64) -> (String, Value) {
    let h = heat(items, p, now);
    let rows = heat_rows(items);
    (
        "PetHeatUpdateCommand".to_string(),
        json!({
            "heatState": heat_state(items, p, now, false),
            "petHeatAmountMax": heat_cap(rows, h),
            "heatLevel": heat_level(rows, h) as i64,
            "petHeatAmount": py_round2(h),
        }),
    )
}

/// `repair_cost()`: free with Premium (every player).
fn repair_cost(items: &ItemData, p: &Profile, settings: &Settings) -> i64 {
    if !owned(p) || premium() {
        return 0;
    }
    let level = p.d["pet"].get("level").and_then(num).unwrap_or(0.0) as usize;
    let n = pet(items)["levels"]
        .get(level)
        .and_then(|l| l.get("repair_uridium"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    settings.price("service_price", n, Some("pet"))
}

/// `repair_button()`: shown when the P.E.T. was destroyed.
pub fn repair_button(items: &ItemData, p: &Profile, settings: &Settings) -> (String, Value) {
    (
        "PetUIRepairButtonCommand".to_string(),
        json!({
            "enabled": owned(p) && p.d["pet"].get("destroyed").is_some_and(truthy),
            "repairCosts": repair_cost(items, p, settings),
        }),
    )
}

/// `login_msgs()`: after the map has loaded, the repair button if destroyed and the HEAT gauge.
pub fn login_msgs(items: &ItemData, settings: &Settings, p: &mut Profile, now: f64) -> Vec<Msg> {
    if !owned(p) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if p.d["pet"].get("destroyed").is_some_and(truthy) {
        out.push(repair_button(items, p, settings));
    }
    out.push(heat_msg(items, p, now));
    out
}

fn pet_levels(items: &ItemData) -> &[Value] {
    pet(items)["levels"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn level_row(items: &ItemData, level: i64) -> Value {
    pet_levels(items)
        .get(level.max(0) as usize)
        .cloned()
        .unwrap_or(json!({}))
}

/// The fitted item ids of a P.E.T. slot in the active config.
fn config_ids(p: &mut Profile, slot: &str) -> Vec<i64> {
    p.pet_config(None, None)
        .get(slot)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| num(i).map(|n| n as i64))
        .collect()
}

fn loadout_loots(_items: &ItemData, p: &mut Profile, slot: &str) -> Vec<String> {
    let ids = config_ids(p, slot);
    let mut out = Vec::new();
    for i in ids {
        if let Some(loot) = p.d["items"].get(i.to_string()).and_then(Value::as_str) {
            out.push(loot.to_string());
        }
    }
    out
}

/// `at_level`: an item's value at level `lv` (lists are the levels' values).
fn at_level_value(info: &Value, key: &str, lv: i64) -> f64 {
    match info.get(key) {
        Some(Value::Array(a)) => {
            let idx = (lv.max(1).min(a.len() as i64) - 1).max(0) as usize;
            a.get(idx).and_then(num).unwrap_or(0.0)
        }
        Some(v) => num(v).unwrap_or(0.0),
        None => 0.0,
    }
}

pub fn open_slots(items: &ItemData, p: &mut Profile, slot: &str) -> i64 {
    if slot == "visual" {
        return 1;
    }
    let bought = p.d["pet"]["slot"].get(slot).and_then(num).unwrap_or(0.0) as i64;
    if slot == "generators" {
        let mut worn = 0i64;
        for (_, s) in p.d["ships"].as_object().into_iter().flatten() {
            for (_, cfg) in s
                .get("pet_config")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                let n = cfg
                    .get(slot)
                    .and_then(Value::as_array)
                    .map_or(0, |a| a.len()) as i64;
                worn = worn.max(n);
            }
        }
        return bought.max(worn);
    }
    let level = p.d["pet"].get("level").and_then(num).unwrap_or(0.0) as i64;
    let row = level_row(items, level)["slot"]
        .get(slot)
        .and_then(num)
        .unwrap_or(0.0) as i64;
    bought.max(row)
}

fn slot_price(items: &ItemData, settings: &Settings, p: &mut Profile, slot: &str) -> i64 {
    let n = open_slots(items, p, slot) as usize;
    let petd = pet(items);
    let prices = petd["slot_prices"].get(slot).and_then(Value::as_array);
    let max = petd["max_slots"].get(slot).and_then(num).unwrap_or(0.0) as usize;
    match prices {
        Some(prices) if n < max.min(prices.len()) => settings
            .price(
                "service_price",
                prices[n].as_i64().unwrap_or(0),
                Some("pet"),
            )
            .max(1),
        _ => 0,
    }
}

fn rename_price(items: &ItemData, settings: &Settings) -> i64 {
    settings.price(
        "service_price",
        pet(items)["rename_uridium"].as_i64().unwrap_or(0),
        Some("pet"),
    )
}

fn next_xp(items: &ItemData, p: &Profile) -> Value {
    let level = p.d["pet"].get("level").and_then(num).unwrap_or(0.0) as usize;
    let rows = pet_levels(items);
    if level + 1 < rows.len() {
        rows[level + 1]["ep"].clone()
    } else {
        p.d["pet"].get("ep").cloned().unwrap_or(json!(0))
    }
}

/// `proto('hp')`: the AI-HP protocol's bonus (N.O.V.A. modifiers not ported).
fn proto_hp(items: &ItemData, p: &mut Profile) -> f64 {
    let ids = config_ids(p, "protocols");
    let protocols = pet(items)["protocols"].clone();
    let mut sum = 0.0;
    for iid in ids {
        let (loot, lv) = {
            let Some(loot) = p.d["items"].get(iid.to_string()).and_then(Value::as_str) else {
                continue;
            };
            let lv =
                p.d.get("item_level")
                    .and_then(|m| m.get(iid.to_string()))
                    .and_then(num)
                    .unwrap_or(0.0) as i64;
            (loot.to_string(), lv)
        };
        if let Some(info) = protocols.get(loot.as_str()) {
            sum += at_level_value(info, "hp", lv);
        }
    }
    sum
}

fn per_heat(items: &ItemData, p: &Profile) -> f64 {
    let s = p.ship(None);
    let loot = s["lootId"].as_str().unwrap_or("");
    let design = s.get("design").and_then(Value::as_str).unwrap_or("");
    let row = &items.e["ships"][loot];
    items.e["designs"]
        .get(design)
        .and_then(|o| o.get("per_heat"))
        .or_else(|| row.get("per_heat"))
        .and_then(num)
        .unwrap_or(0.0)
}

fn heat_bonuses(items: &ItemData, p: &mut Profile, now: f64) -> serde_json::Map<String, Value> {
    let rows = heat_rows(items);
    let lv = heat_level(rows, heat(items, p, now));
    let mut out: serde_json::Map<String, Value> = serde_json::Map::new();
    for r in rows.iter().take(lv + 1).skip(1) {
        for (k, v) in r["bonus"].as_object().into_iter().flatten() {
            let cur = out.get(k).and_then(num).unwrap_or(0.0);
            out.insert(k.clone(), json!(cur + v.as_f64().unwrap_or(0.0)));
        }
    }
    let per = per_heat(items, p) * lv as f64;
    if per != 0.0 {
        for v in out.values_mut() {
            let cur = v.as_f64().unwrap_or(0.0);
            *v = json!(cur + per);
        }
        for k in [
            "npc",
            "pvp_damage",
            "hp",
            "shield_penetration",
            "hit",
            "evasion",
        ] {
            out.entry(k.to_string()).or_insert(json!(per));
        }
    }
    out
}

fn hp_max(items: &ItemData, p: &mut Profile, now: f64) -> i64 {
    let petd = pet(items);
    let base = petd["hp"].as_f64().unwrap_or(0.0)
        + petd["hp_upgrade"]["step"].as_f64().unwrap_or(0.0)
            * p.d["pet"].get("hp_upgrade").and_then(num).unwrap_or(0.0);
    let proto = proto_hp(items, p);
    let heat_hp = heat_bonuses(items, p, now)
        .get("hp")
        .and_then(num)
        .unwrap_or(0.0);
    (base * (1.0 + proto + heat_hp)) as i64
}

/// `view()`: `HangarShipsCommand.petView` (the P.E.T. panel).
/// `heat_lv`: the HEAT level of the current heat.
pub fn heat_lv(items: &ItemData, p: &mut Profile, now: f64) -> i64 {
    if !owned(p) {
        return 0;
    }
    let points = heat(items, p, now);
    let rows = pet(items)["heat"]["levels"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    heat_level(&rows, points) as i64
}

pub fn view(items: &ItemData, settings: &Settings, p: &mut Profile, now: f64) -> Value {
    let zeros: [(&str, Value); 25] = [
        ("petHeatSlotPrice", json!(0)),
        ("maxGearSlots", json!(0)),
        ("petGearsSlotPrice", json!(0)),
        ("rootId", json!("")),
        ("petProtocolsSlotPrice", json!(0)),
        ("maxFuel", json!(0)),
        ("maxLaserSlots", json!(0)),
        ("petRenamePrice", json!(0)),
        ("maxHeatSlots", json!(0)),
        ("expNextLevel", json!(0)),
        ("shieldGenerators", json!(0)),
        ("fuel", json!(0)),
        ("hitPoints", json!(0)),
        ("petGeneratorsSlotPrice", json!(0)),
        ("petLasersSlotPrice", json!(0)),
        ("exp", json!(0)),
        ("maxHitPoints", json!(0)),
        ("damageDistribution", json!(0)),
        ("level", json!(0)),
        ("maxDamageDistribution", json!(0)),
        ("maxProtocolSlots", json!(0)),
        ("lasers", json!(0)),
        ("maxGeneratorSlots", json!(0)),
        ("name", json!("")),
        ("maxLasers", json!(0)),
    ];
    let mut base: serde_json::Map<String, Value> =
        zeros.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    if owned(p) {
        let petd = pet(items);
        let lasers = loadout_loots(items, p, "lasers");
        let generators = loadout_loots(items, p, "generators");
        let hp = hp_max(items, p, now);
        let level = p.d["pet"].get("level").cloned().unwrap_or(json!(0));
        let hit = p.d["pet"].get("hp").and_then(num).unwrap_or(0.0) as i64;
        let fuel = p.d["pet"].get("fuel").and_then(num).unwrap_or(0.0) as i64;
        let mut set = |k: &str, v: Value| {
            base.insert(k.to_string(), v);
        };
        set("rootId", petd["loot"].clone());
        set("name", p.d["pet"].get("name").cloned().unwrap_or(json!("")));
        set("level", level);
        set("exp", p.d["pet"].get("ep").cloned().unwrap_or(json!(0)));
        set("expNextLevel", next_xp(items, p));
        set("hitPoints", json!(hit));
        set("maxHitPoints", json!(hp));
        set("fuel", json!(fuel));
        set("maxFuel", petd["max_fuel"].clone());
        set("lasers", json!(lasers.len() as i64));
        set("maxLasers", json!(open_slots(items, p, "lasers")));
        set("shieldGenerators", json!(generators.len() as i64));
        set("maxLaserSlots", json!(open_slots(items, p, "lasers")));
        set(
            "maxGeneratorSlots",
            json!(open_slots(items, p, "generators")),
        );
        set("maxGearSlots", json!(open_slots(items, p, "gears")));
        set("maxProtocolSlots", json!(open_slots(items, p, "protocols")));
        set(
            "petLasersSlotPrice",
            json!(slot_price(items, settings, p, "lasers")),
        );
        set(
            "petGeneratorsSlotPrice",
            json!(slot_price(items, settings, p, "generators")),
        );
        set(
            "petGearsSlotPrice",
            json!(slot_price(items, settings, p, "gears")),
        );
        set(
            "petProtocolsSlotPrice",
            json!(slot_price(items, settings, p, "protocols")),
        );
        set("maxHeatSlots", json!(open_slots(items, p, "heat")));
        set(
            "petHeatSlotPrice",
            json!(slot_price(items, settings, p, "heat")),
        );
        set("petRenamePrice", json!(rename_price(items, settings)));
    }
    base.insert("_".into(), json!("HangarShipPetView"));
    Value::Object(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lo_data::GameData;
    use std::path::Path;

    fn items() -> ItemData {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        ItemData::load(&GameData::new(dir.canonicalize().expect("data"), None)).expect("items")
    }

    fn profile(pet: Value) -> Profile {
        Profile::from_value("x.json", json!({"pet": pet}))
    }

    #[test]
    fn no_pet_has_no_login_messages() {
        let items = items();
        let mut p = Profile::from_value("x.json", json!({}));
        assert!(login_msgs(&items, &Settings::unbound(), &mut p, 1000.0).is_empty());
    }

    #[test]
    fn heat_gauge() {
        let items = items();
        let mut p = profile(json!({"level": 1, "heat": 0.0, "heat_time": 1000.0}));
        let (name, f) = heat_msg(&items, &mut p, 1000.0);
        assert_eq!(name, "PetHeatUpdateCommand");
        assert_eq!(f["heatState"], STABLE);
        assert_eq!(f["heatLevel"], 0);
        assert_eq!(f["petHeatAmountMax"], 75.0);
        assert_eq!(f["petHeatAmount"], 0.0);
    }

    #[test]
    fn heat_cools_at_the_series_rate() {
        let items = items();
        let mut p = profile(json!({"level": 1, "heat": 100.0, "heat_time": 999.0}));
        // one second at 0.5/s: still above the 75 threshold, so it simply drops by 0.5
        let (_, f) = heat_msg(&items, &mut p, 1000.0);
        assert_eq!(f["petHeatAmount"], 99.5);
        assert_eq!(f["heatLevel"], 1);
    }

    #[test]
    fn destroyed_pet_shows_the_repair_button() {
        let items = items();
        let mut p =
            profile(json!({"level": 1, "heat": 0.0, "heat_time": 1000.0, "destroyed": true}));
        let msgs = login_msgs(&items, &Settings::unbound(), &mut p, 1000.0);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].0, "PetUIRepairButtonCommand");
        assert_eq!(msgs[0].1["enabled"], true);
        assert_eq!(msgs[0].1["repairCosts"], 0);
        assert_eq!(msgs[1].0, "PetHeatUpdateCommand");
    }
}
