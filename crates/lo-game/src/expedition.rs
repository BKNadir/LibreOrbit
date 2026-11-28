//! Deep Space Echoes (`echoes.py`), first refusals: a ship selection that is empty (or wrong) and a ship that cannot
//! be used for the run. The hall, the level list and the run come next.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::shop::Shop;
use serde_json::{Value, json};

#[derive(Default)]
pub struct Expedition;

impl Expedition {
    pub fn new() -> Expedition {
        Expedition
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "ExpeditionSelectShipRequest"
                | "ExpeditionActivateShipRequest"
                | "ExpeditionShipListRequest"
        )
    }

    fn state(&self, p: &mut lo_save::Profile) {
        let d = p.d.as_object_mut().expect("profile");
        let pve = d
            .entry("pve")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("pve");
        let s = pve
            .entry("echoes")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("echoes");
        if s.get("period").and_then(Value::as_str).is_none() {
            s.insert("period".into(), json!(""));
            s.entry("level".to_string()).or_insert(json!(1));
            s.entry("highest".to_string()).or_insert(json!(0));
            s.entry("first".to_string()).or_insert_with(|| json!([]));
            s.entry("roster".to_string()).or_insert_with(|| json!([]));
            s.entry("none".to_string()).or_insert_with(|| json!([]));
            s.entry("order".to_string()).or_insert_with(|| json!({}));
            s.entry("run".to_string()).or_insert(json!(false));
            p.mark_dirty();
        }
    }

    fn ship_cmd(&self, items: &ItemData, p: &mut lo_save::Profile, sid: &str) -> Value {
        let s = p.d["ships"][sid].clone();
        let loot = s["lootId"].as_str().unwrap_or("").to_string();
        let row = &items.e["ships"][&loot];
        let active = p.d["active_ship"].as_str() == Some(sid);
        let g = if active {
            p.d["ship"].clone()
        } else {
            s.get("hull").cloned().unwrap_or_else(|| json!({}))
        };
        let cfg = p.config(None, Some(sid));
        let hp = row["hp"].as_i64().unwrap_or(0);
        let none = p.d["pve"]["echoes"]["none"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|x| x.as_i64() == s["hangarId"].as_i64());
        json!({
            "_": "ExpeditionShipCommand",
            "hangarId": s["hangarId"],
            "generators": cfg.get("generators").and_then(Value::as_array).map_or(0, Vec::len),
            "maxNano": hp,
            "nano": g.get("nanoHull").and_then(Value::as_i64).unwrap_or(0),
            "maxShield": if active { p.d["ship"].get("shieldMax").and_then(Value::as_i64).unwrap_or(0) } else { 0 },
            "extras": cfg.get("extra").and_then(Value::as_array).map_or(0, Vec::len),
            "hp": g.get("hitPoints").and_then(Value::as_i64).unwrap_or(hp),
            "modules": cfg.get("upgrades").and_then(Value::as_array).map_or(0, Vec::len),
            "destroyed": none,
            "lootId": p.ship_look(Some(sid)),
            "shield": if active { p.d["ship"].get("shield").and_then(Value::as_i64).unwrap_or(0) } else { 0 },
            "maxHp": hp,
            "lasers": cfg.get("laser").and_then(Value::as_array).map_or(0, Vec::len),
            "rockets": cfg.get("rocket").and_then(Value::as_array).map_or(0, Vec::len),
        })
    }

    pub fn handle(
        &self,
        name: &str,
        shop: &Shop,
        items: &ItemData,
        p: &mut lo_save::Profile,
        f: &Value,
    ) -> Vec<Msg> {
        if name == "ExpeditionShipListRequest" {
            self.state(p);
            let mut sids: Vec<String> = p.d["ships"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, s)| !s.get("on_loan").is_some_and(lo_core::settings::truthy))
                .map(|(k, _)| k.clone())
                .collect();
            sids.sort_by_key(|k| k.parse::<i64>().unwrap_or(0));
            return vec![(
                "ExpeditionShipListCommand".to_string(),
                json!({"shipCommands": sids.iter().map(|sid| self.ship_cmd(items, p, sid)).collect::<Vec<_>>()}),
            )];
        }
        if name == "ExpeditionSelectShipRequest" {
            let ids = f
                .get("hangarId")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            // an empty selection cannot be a roster: refusal, as `select_ships` does
            let _ = ids;
            return vec![
                (
                    "ExpeditionSelectShipCommand".to_string(),
                    json!({"result": false, "stack": shop.stack_msg("eqt_error_generic")}),
                ),
                (
                    "ExpeditionShowUiCommand".to_string(),
                    json!({"type": 6, "param0": "", "param1": ""}),
                ),
            ];
        }
        // the ship is not in the run's roster: the fork's on-screen text
        vec![Shop::screen("This ship cannot be used.")]
    }
}
