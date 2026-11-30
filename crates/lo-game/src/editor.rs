//! The character editor's statistics tab (`save_editor.stats`): the rank points, alien and player kills, deaths, gates
//! (completion and times), the best of the modes and the names that can be added.

use crate::ranks::{Ranks, counters};
use lo_data::GameData;
use lo_save::Profile;
use serde_json::{Map, Value, json};

fn int(v: Option<&Value>) -> i64 {
    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
        .unwrap_or(0)
}

fn name_of(r: &Ranks, table: &str, k: &str, fallback: String) -> String {
    r.r[table]
        .get(k)
        .and_then(|x| x.get("name"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
}

/// `stats`: the editor's statistics tab.
pub fn stats(ranks: &Ranks, data: &GameData, p: &mut Profile, now: f64) -> Value {
    let c = counters(p).clone();
    let mut npc: Vec<(i64, Value)> = c["npc"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, n)| int(Some(n)) != 0)
        .map(|(k, n)| {
            let name = name_of(ranks, "npc_points", k, format!("#{k}"));
            let points = int(ranks.r["npc_points"].get(k).and_then(|x| x.get("points")));
            (int(Some(n)), json!([name, int(Some(n)), points, k]))
        })
        .collect();
    npc.sort_by_key(|(n, _)| -*n);
    let mut player: Vec<(i64, Value)> = c["player"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, n)| int(Some(n)) != 0)
        .map(|(k, n)| {
            let fallback = k.replace("ship_", "");
            let name = name_of(ranks, "ship_points", k, fallback);
            (int(Some(n)), json!([name, int(Some(n)), k]))
        })
        .collect();
    player.sort_by_key(|(n, _)| -*n);
    let gates_data = data.raw("gates.json").unwrap_or(Value::Null)["gates"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let roster =
        p.d.get("gates")
            .and_then(|g| g.get("gates"))
            .cloned()
            .unwrap_or_else(|| json!({}));
    let duration = p.d.get("gate_times").cloned().unwrap_or_else(|| json!({}));
    let mut gates = Vec::new();
    for (k, g) in &gates_data {
        let done = roster
            .get(k)
            .and_then(|r| r.get("done"))
            .map_or(0, |v| int(Some(v)));
        if done == 0 && duration.get(k).is_none() {
            continue;
        }
        let mut row = Map::new();
        row.insert("key".into(), json!(k));
        row.insert(
            "name".into(),
            g.get("name").cloned().unwrap_or_else(|| json!(k)),
        );
        row.insert("done".into(), json!(done));
        if let Some(extra) = duration.get(k).and_then(Value::as_object) {
            for (f, v) in extra {
                row.insert(f.clone(), v.clone());
            }
        }
        gates.push(Value::Object(row));
    }
    let pve = p.d.get("pve").cloned().unwrap_or_else(|| json!({}));
    let trip_max =
        p.d.get("mimesis")
            .and_then(|m| m.get("trips"))
            .and_then(Value::as_array)
            .and_then(|a| a.iter().map(|v| int(Some(v))).max())
            .unwrap_or(0);
    let mut npc_names: Vec<Value> = ranks.r["npc_points"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| json!([k, name_of(ranks, "npc_points", k, format!("#{k}"))]))
        .collect();
    npc_names.sort_by_key(|x| {
        x.get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    });
    let mut ship_names: Vec<Value> = ranks.r["ship_points"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| json!([k, name_of(ranks, "ship_points", k, k.clone())]))
        .collect();
    ship_names.sort_by_key(|x| {
        x.get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    });
    let gate_names: Vec<Value> = gates_data
        .iter()
        .map(|(k, g)| json!([k, g.get("name").cloned().unwrap_or_else(|| json!(k))]))
        .collect();
    json!({
        "points": ranks.breakdown(p, now),
        "npc": npc.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "player": player.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "death": {
            "enemy": c["death_by_enemy"], "radiation": c["death_by_radiation"], "other": c["death_other"],
        },
        "quest": c["quest"],
        "friendly": c["friendly"],
        "gates": gates,
        "modes": {
            "ebl": int(pve.get("ebl").and_then(|x| x.get("best"))),
            "labyrinth": int(p.d.get("labyrinth").and_then(|x| x.get("hunts"))),
            "mimesis": trip_max,
        },
        "play_sec": int(p.d.get("play_sec")),
        "phoenix": int(c.get("phoenix")),
        "npc_names": npc_names,
        "ship_names": ship_names,
        "gate_names": gate_names,
    })
}
