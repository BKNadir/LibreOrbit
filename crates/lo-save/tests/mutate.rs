//! The profile's mutations (`player_profile.py`: `_add_item`, `new_item`, `add_ship`, `add_drone`, `add_ammo`,
//! `item_id`): the ids and counters a purchase or a reward changes.

use lo_save::Profile;
use serde_json::json;

fn profile() -> Profile {
    let d = json!({
        "items": {"100": "equipment_weapon_laser_lf-1"},
        "item_id": {"equipment_weapon_laser_lf-1": 42},
        "ships": {"7": {"lootId": "ship_liberator", "hangarId": 3, "configs": {"1": {}, "2": {}},
                        "active_config": 1, "favorite": false, "drone_config": {"1": {}, "2": {}}}},
        "active_ship": 7,
        "drones": [],
        "ammunition": {},
    });
    Profile::from_value("mutate-test.json", d)
}

#[test]
fn a_new_item_gets_the_id_after_the_ones_in_the_recording() {
    let mut p = profile();
    // Python: max(ids in the save, 99,000,000) + 1
    assert_eq!(p.add_item("equipment_weapon_laser_lf-2"), 99_000_001);
    assert_eq!(p.add_item("equipment_weapon_laser_lf-2"), 99_000_002);
    assert_eq!(p.d["next_id"], json!(99_000_003));
    assert_eq!(p.d["items"]["99000001"], "equipment_weapon_laser_lf-2");
}

#[test]
fn a_new_item_keeps_its_level_only_above_one() {
    let mut p = profile();
    let a = p.new_item("equipment_weapon_laser_lf-2", 1);
    let b = p.new_item("pet_gear_protocol-ai-eco", 3);
    assert!(p.d["item_level"].get(a.to_string()).is_none());
    assert_eq!(p.d["item_level"][b.to_string()], 3);
}

#[test]
fn a_new_ship_gets_the_next_ids() {
    let mut p = profile();
    assert_eq!(p.add_ship("ship_goliath"), 8);
    assert_eq!(p.d["ships"]["8"]["hangarId"], 4);
    assert_eq!(p.d["ships"]["8"]["configs"], json!({"1": {}, "2": {}}));
    assert_eq!(p.d["ships"]["8"]["active_config"], 1);
    assert_eq!(p.d["ships"]["8"]["favorite"], false);
}

#[test]
fn a_new_drone_is_level_one() {
    let mut p = profile();
    assert_eq!(p.add_drone("drone_flax"), 1);
    assert_eq!(p.add_drone("drone_iris"), 2);
    assert_eq!(
        p.d["drones"][0],
        json!({"uid": 1, "lootId": "drone_flax", "level": 1, "points": 0})
    );
}

#[test]
fn ammo_is_counted_per_item() {
    let mut p = profile();
    assert_eq!(p.add_ammo("ammunition_laser_lcb-10", 100.0), 100.0);
    assert_eq!(p.add_ammo("ammunition_laser_lcb-10", 10.0), 110.0);
    assert_eq!(p.add_ammo("ammunition_laser_mcb-25", 5.0), 5.0);
}

#[test]
fn item_id_is_the_recorded_one_or_crc32_derived() {
    let p = profile();
    assert_eq!(p.item_id_of("equipment_weapon_laser_lf-1"), 42);
    // Python: 900000000 + zlib.crc32(b'resource_x') % 90000000
    let n = p.item_id_of("resource_x");
    assert!((900_000_000..990_000_000).contains(&n));
    assert_eq!(p.item_id_of("resource_x"), n);
}

#[test]
fn crc32_matches_the_standard_check_value() {
    assert_eq!(lo_save::mutate::pycrc::crc32(b"123456789"), 0xCBF4_3926);
}
