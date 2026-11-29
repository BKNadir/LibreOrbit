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

/// The client keys for this server (Obsidian client note): the 12 the server emits plus the 10 conditional or
/// client-side texts. All must be in flashres, or `0|A|STM|<key>` would become `0|A|CSTM|<key>|-1`.
const CLIENT_TEXTS: [&str; 22] = [
    "jumplevelfalse",
    "jumpgate_failed_no_gate",
    "jumpgate_failed_pvp_map",
    "msg_hidden_pirate_map_no_silverkey",
    "msg_equip_ready",
    "msg_equip_not_ready",
    "msg_infiltration_spawned_map_single",
    "msg_infiltration_spawned_map_multi",
    "msg_infiltration_success",
    "msg_infiltration_defeat",
    "msg_booty-key-green_auto_buy_not_active",
    "msg_booty-key-green_auto_purchased",
    "msg_booty-key-green_no_uridium_for_auto_buy",
    "msg_booty-key-green_received_p",
    "msg_booty-key-green_received_s",
    "msg_loot_failed_no_booty-key-green",
    "ttip_booty-key-green",
    "jumpgate_failed_broken",
    "jumpgate_failed_event_end",
    "jumpgate_failed_no_key_activated",
    "jumpgate_failed_player_level_too_high",
    "jumpgate_failed_server_restart_soon",
];

#[test]
fn map_tips_and_text_keys_are_known() {
    let npc = read("data/npc.json");
    let types = npc["types"].as_object().expect("npc types");
    // The client's lib_ships ids (`ShipCreateCommand.typeId`). The spacemap `<npc id>` space is distinct: a map tip
    // must be a lib_ships id, never a spacemap id (Recruit/Aider Streuner are 152/153, valid lib_ships assets).
    let ships: HashSet<i64> = read("crates/lo-game/tests/fixtures/lib_ships_ids.json")["ids"]
        .as_array()
        .expect("lib_ships ids")
        .iter()
        .filter_map(Value::as_i64)
        .collect();
    for (map, rules) in npc["maps"].as_object().expect("npc maps") {
        for g in rules["npc"].as_array().into_iter().flatten() {
            let tip = g["tip"].as_str().unwrap_or("");
            assert!(
                types.contains_key(tip),
                "map {map}: the NPC tip {tip} is not in npc.json's types"
            );
            if let Ok(id) = tip.parse::<i64>() {
                assert!(
                    ships.contains(&id),
                    "map {map}: the NPC tip {tip} is not a client lib_ships id"
                );
            }
        }
    }

    let keys: HashSet<String> = read("data/flashres_keys.json")["keys"]
        .as_array()
        .expect("flashres keys")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    for key in CLIENT_TEXTS {
        assert!(
            keys.contains(key),
            "the text key {key} is not in the client's flashres list: it would be sent as CSTM"
        );
    }
}
