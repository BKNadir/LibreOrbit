//! The server's NPC types and legacy text keys against the game data: every map rule's tip is a known type, and every
//! text key the server emits is in the client's flashres list (otherwise `legacy_protocol` would send
//! `0|A|CSTM|<key>|-1` instead of the client's text).

use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(path)).expect(path)).expect("json")
}

/// The flashres keys the server emits (`world.py`, `infiltration.py`, `loot.py`, the box's `missing_message`).
const TEXTS: [&str; 12] = [
    "jumplevelfalse",
    "jumpgate_failed_no_gate",
    "jumpgate_failed_pvp_map",
    "msg_hidden_pirate_map_no_silverkey",
    "msg_equip_ready",
    "msg_equip_not_ready",
    "msg_infiltration_spawned_map_single",
    "msg_infiltration_success",
    "msg_infiltration_defeat",
    "msg_booty-key-green_auto_buy_not_active",
    "msg_booty-key-green_no_uridium_for_auto_buy",
    "msg_loot_failed_no_booty-key-green",
];

#[test]
fn map_tips_and_text_keys_are_known() {
    let npc = read("data/npc.json");
    let types = npc["types"].as_object().expect("npc types");
    for (map, rules) in npc["maps"].as_object().expect("npc maps") {
        for g in rules["npc"].as_array().into_iter().flatten() {
            let tip = g["tip"].as_str().unwrap_or("");
            assert!(
                types.contains_key(tip),
                "map {map}: the NPC tip {tip} is not in npc.json's types"
            );
        }
    }

    let keys: HashSet<String> = read("data/flashres_keys.json")["keys"]
        .as_array()
        .expect("flashres keys")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    for key in TEXTS {
        assert!(
            keys.contains(key),
            "the text key {key} is not in the client's flashres list: it would be sent as CSTM"
        );
    }
}
