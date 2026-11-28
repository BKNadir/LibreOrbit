//! Answers P.E.T. login queries, for `tools/pet_diff` (the same queries go to OpenOrbit's `pet.py`).
//!
//! `pet_query <data dir> <queries.json>`: prints one JSON list of messages per query. The clock is fixed by each query.

use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::items::ItemData;
use lo_game::pet;
use lo_save::Profile;
use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [data_dir, queries] = args.as_slice() else {
        eprintln!("usage: pet_query <data dir> <queries.json>");
        std::process::exit(2);
    };
    let qs: Value =
        serde_json::from_str(&std::fs::read_to_string(queries).expect(queries)).expect(queries);
    let data = GameData::from_env(data_dir);
    let items = ItemData::load(&data).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    let settings = Settings::unbound();
    let mut out = Vec::new();
    for q in qs.as_array().cloned().unwrap_or_default() {
        let d = match q.get("pet") {
            Some(pet) if !pet.is_null() => serde_json::json!({"pet": pet}),
            _ => serde_json::json!({}),
        };
        let mut p = Profile::from_value("x.json", d);
        let now = q["now"].as_f64().unwrap_or(0.0);
        let msgs: Vec<Value> = pet::login_msgs(&items, &settings, &mut p, now)
            .into_iter()
            .map(|(name, f)| serde_json::json!([name, f]))
            .collect();
        out.push(Value::Array(msgs));
    }
    println!(
        "{}",
        serde_json::to_string(&Value::Array(out)).expect("json")
    );
}
