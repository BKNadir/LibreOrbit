//! The green booty key bought silently when a keyed box is collected without one (`world.py`'s `open_booty` ->
//! `shop.auto_buy(key, 1)` -> `buy(quick=True)`): the shop price is charged, the key lands in the resource storage,
//! and a quick buy with too little uridium grants nothing and says nothing.

use lo_core::pyrandom::Random;
use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::event_calendar::EventCalendar;
use lo_game::items::ItemData;
use lo_game::ship_module::ShipModules;
use lo_game::shop::Shop;
use lo_game::skill_tree::SkillTree;
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

const KEY: &str = "resource_booty-key";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn profile(uridium: i64) -> Profile {
    Profile::from_value(
        "test.json",
        json!({
            "pilot": {"userName": "Tester", "userId": 42, "credits": 0, "uridium": uridium},
            "ships": {}, "drones": [], "items": {}, "other_items": {},
        }),
    )
}

#[test]
fn auto_buy_green_key() {
    let data = GameData::new(root().join("data"), None);
    let shop = Shop::load(&data).expect("shop");
    let items = ItemData::load(&data).expect("items");
    let modules = ShipModules::load(&data).expect("modules");
    let skills = SkillTree::load(&data).expect("skill_tree");
    let settings = Settings::unbound();
    let cal = EventCalendar::load(&data, Arc::new(Settings::unbound())).expect("calendar");
    let menu: Map<String, Value> = Map::new();
    let f = json!({"lootId": KEY, "amount": 1});
    let mut rng = Random::new(1);
    let logs = RefCell::new(Vec::new());
    let log = |s: &str| logs.borrow_mut().push(s.to_string());

    // Enough uridium: the key is bought at the shop price.
    let mut p = profile(100_000);
    let out = shop.buy(
        &items,
        &modules,
        &skills,
        &settings,
        Some(&cal),
        &mut p,
        &menu,
        &mut rng,
        &f,
        true,
        false,
        0.0,
        &log,
    );
    assert!(
        out.is_some(),
        "a quick buy still answers (empty on failure)"
    );
    assert_eq!(p.resource(KEY), 1.0, "the key is in the resource storage");
    let left = p.d["pilot"]["uridium"].as_i64().unwrap_or(0);
    assert!(
        0 < left && left < 100_000,
        "the shop price is charged ({left} uridium left)"
    );

    // Too little uridium: nothing is charged and nothing is granted (the session then sends the client's text).
    let mut p = profile(0);
    let out = shop.buy(
        &items,
        &modules,
        &skills,
        &settings,
        Some(&cal),
        &mut p,
        &menu,
        &mut rng,
        &f,
        true,
        false,
        0.0,
        &log,
    );
    assert_eq!(out, Some(Vec::new()));
    assert_eq!(p.resource(KEY), 0.0);
    assert_eq!(p.d["pilot"]["uridium"].as_i64(), Some(0));
    assert!(
        logs.borrow().iter().any(|l| l.contains("not enough money")),
        "OpenOrbit logs the failed purchase: {:?}",
        logs.borrow()
    );
}
