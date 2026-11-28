//! Answers ship module queries, for `tools/ship_module_diff` (the same queries go to OpenOrbit's `ship_module.py`).
//!
//! `ship_module_query <data dir> <queries.json>`: prints one JSON list of answers. The rolls are seeded so both sides
//! draw the same numbers (`lo_core::pyrandom`).

use lo_core::pyrandom::Random;
use lo_data::GameData;
use lo_game::ship_module::ShipModules;
use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [data_dir, queries] = args.as_slice() else {
        eprintln!("usage: ship_module_query <data dir> <queries.json>");
        std::process::exit(2);
    };
    let qs: Value =
        serde_json::from_str(&std::fs::read_to_string(queries).expect(queries)).expect(queries);
    let data = GameData::from_env(data_dir);
    let m = ShipModules::load(&data).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    let mut out = Vec::new();
    for q in qs.as_array().cloned().unwrap_or_default() {
        let op = q["op"].as_str().unwrap_or("");
        let ans = match op {
            "slots" => serde_json::json!(m.slots(q["ship"].as_str().unwrap_or(""))),
            "unstable" => serde_json::json!(m.unstable(q["loot"].as_str().unwrap_or(""))),
            "kind" => q
                .get("loot")
                .and_then(Value::as_str)
                .and_then(|l| m.kind(l))
                .map_or(Value::Null, |k| serde_json::json!(k)),
            "ship_ids" => {
                let loots: Vec<String> = q["loots"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                serde_json::json!(m.ship_ids(&loots))
            }
            "roll" => {
                let mut rng = Random::new(q["seed"].as_i64().unwrap_or(0));
                m.roll(q["loot"].as_str().unwrap_or(""), &mut rng)
            }
            other => {
                eprintln!("unknown op {other:?}");
                std::process::exit(2);
            }
        };
        out.push(ans);
    }
    println!(
        "{}",
        serde_json::to_string(&Value::Array(out)).expect("json")
    );
}
