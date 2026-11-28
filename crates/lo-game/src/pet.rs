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

/// `heat_level(points)`: the HEAT level, the largest threshold reached.
fn heat_level(rows: &[Value], points: f64) -> usize {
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

#[cfg(test)]
mod tests {
    use super::*;
    use lo_core::GameData;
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
