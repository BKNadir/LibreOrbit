//! The lasers' properties against OpenOrbit's `lasers.py` (`tests/fixtures/lasers.json`, written by
//! `tools/lasers_diff/gen_fixture.py`): hits with the same seed, bonuses, critical hits, overdrive, range, HP, the
//! Anchorlock slow, the event ammo multipliers and the Fervor tiers.

use lo_core::GameData;
use lo_core::pyrandom::Random;
use lo_game::lasers::Lasers;
use serde_json::Value;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn ship(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn same_as_openorbit() {
    let data = GameData::new(root().join("data"), None);
    let lasers = Lasers::load(&data).expect("lasers");
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("crates/lo-game/tests/fixtures/lasers.json"))
            .expect("fixture"),
    )
    .expect("json");
    for c in fx["name_match"].as_array().unwrap() {
        let laser = c["laser"].as_str().unwrap();
        let target = c["target"].as_str();
        let got = lasers.target_multiplier(laser, target);
        match (got, c["expected"].as_f64()) {
            (Some(a), Some(b)) => assert!(close(a, b), "{laser} {target:?}: {a} != {b}"),
            (None, None) => {}
            (a, b) => panic!("{laser} {target:?}: {a:?} != {b:?}"),
        }
    }
    for c in fx["hit"].as_array().unwrap() {
        let laser = c["laser"].as_str().unwrap();
        let target = c["target"].as_str();
        let pvp = c["pvp"].as_bool().unwrap();
        let mut rng = Random::new(c["seed"].as_i64().unwrap());
        let got = lasers.hit(laser, target, pvp, &mut rng);
        let want = c["expected"].as_f64().unwrap();
        assert!(
            close(got, want),
            "hit {laser} {target:?} pvp={pvp}: {got} != {want}"
        );
    }
    for c in fx["flat"].as_array().unwrap() {
        let got = lasers.flat_extra(&ship(&c["loots"]), c["pvp"].as_bool().unwrap());
        assert!(close(got, c["expected"].as_f64().unwrap()), "flat");
    }
    for c in fx["set"].as_array().unwrap() {
        let got = lasers.set_bonus(&ship(&c["ship"]), c["pvp"].as_bool().unwrap());
        assert!(close(got, c["expected"].as_f64().unwrap()), "set");
    }
    for c in fx["crit"].as_array().unwrap() {
        let s = ship(&c["ship"]);
        let (a, b) = (
            c["expected"][0].as_f64().unwrap(),
            c["expected"][1].as_f64().unwrap(),
        );
        assert!(close(lasers.crit_chance(&s), a), "crit chance");
        assert!(close(lasers.crit_damage(&s), b), "crit damage");
    }
    for c in fx["overdrive"].as_array().unwrap() {
        let got = lasers.overdrive(
            &ship(&c["ship"]),
            c["target"].as_str(),
            c["pvp"].as_bool().unwrap(),
        );
        assert!(close(got, c["expected"].as_f64().unwrap()), "overdrive");
    }
    for c in fx["range"].as_array().unwrap() {
        assert!(
            close(
                lasers.range_factor(&ship(&c["ship"])),
                c["expected"].as_f64().unwrap()
            ),
            "range"
        );
    }
    for c in fx["hp"].as_array().unwrap() {
        assert!(
            close(
                lasers.hp_bonus(&ship(&c["ship"])),
                c["expected"].as_f64().unwrap()
            ),
            "hp"
        );
    }
    for c in fx["slow"].as_array().unwrap() {
        let got = lasers.slow_proc(&ship(&c["ship"]));
        match (got, c["expected"].as_array()) {
            (Some((a, b, d)), Some(w)) => {
                assert!(
                    close(a, w[0].as_f64().unwrap())
                        && close(b, w[1].as_f64().unwrap())
                        && close(d, w[2].as_f64().unwrap()),
                    "slow"
                );
            }
            (None, None) => {}
            _ => panic!("slow mismatch"),
        }
    }
    for c in fx["ammo"].as_array().unwrap() {
        let active = c["active"].as_bool().unwrap();
        let ev = c["event"].as_str().unwrap();
        let got = lasers.event_ammo(
            c["ammo"].as_str().unwrap(),
            c["tip"].as_str(),
            c["name"].as_str(),
            &|e| active && e == ev,
        );
        match (got, c["expected"].as_f64()) {
            (Some(a), Some(b)) => assert!(close(a, b), "ammo"),
            (None, None) => {}
            _ => panic!("ammo mismatch"),
        }
    }
    for c in fx["fervor"].as_array().unwrap() {
        let s = ship(&c["ship"]);
        let mut level = 0i64;
        let mut until = 0.0f64;
        for step in c["steps"].as_array().unwrap() {
            let now = step["now"].as_f64().unwrap();
            lasers.fervor_kill(&s, &mut level, &mut until, now);
            assert_eq!(level, step["level"].as_i64().unwrap(), "fervor level");
            let got = lasers.fervor_bonus(&s, &mut level, until, now);
            assert!(close(got, step["bonus"].as_f64().unwrap()), "fervor bonus");
        }
    }
}
