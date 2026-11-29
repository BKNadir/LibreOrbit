//! Loot boxes (`loot.py`): the keyed boxes of `data/boxes.json`, their weighted draw and the unique rewards
//! (ships, designs, drones) that are never drawn twice.

use lo_core::pyrandom::Random;
use lo_save::Profile;
use serde_json::Value;

const PACKAGE: &str = "package";

/// `data/boxes.json` (`loot.py`'s `K`).
pub struct Loot {
    boxes: Value,
    single: Vec<String>,
    pub bl_repeat_uridium: i64,
}

impl Loot {
    pub fn load(data: &lo_data::GameData) -> Result<Loot, String> {
        let k = data.load("boxes.json").map_err(|e| e.to_string())?;
        Ok(Loot {
            single: k["single"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            bl_repeat_uridium: k["bl_repeat_uridium"].as_i64().unwrap_or(10_000),
            boxes: k["boxes"].clone(),
        })
    }

    /// A unique reward (a ship, a design, a drone): never drawn twice (`loot.unique`).
    pub fn unique(&self, loot: &str) -> bool {
        self.single.iter().any(|p| loot.starts_with(p.as_str())) || loot.contains("_design_")
    }

    /// Whether the player already owns a unique reward (`loot.owned`).
    pub fn owned(&self, p: &Profile, loot: &str) -> bool {
        if loot.contains("_design_") {
            let designed = p.d["ships"].as_object().is_some_and(|m| {
                m.values().any(|s| {
                    s.get("designs")
                        .and_then(Value::as_array)
                        .is_some_and(|a| a.iter().any(|d| d.as_str() == Some(loot)))
                })
            });
            return designed || p.resource(loot) > 0.0;
        }
        if loot.starts_with("ship_") {
            return p.d["ships"].as_object().is_some_and(|m| {
                m.values()
                    .any(|s| s.get("lootId").and_then(Value::as_str) == Some(loot))
            });
        }
        if loot.starts_with("drone_")
            && p.d["drones"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|d| d.get("lootId").and_then(Value::as_str) == Some(loot))
            })
        {
            return true;
        }
        p.resource(loot) > 0.0
            || p.d["items"]
                .as_object()
                .is_some_and(|m| m.values().any(|v| v.as_str() == Some(loot)))
    }

    fn design(&self, r: &Value) -> bool {
        r[0].as_str() == Some(PACKAGE) || r[0].as_str().is_some_and(|l| self.unique(l))
    }

    fn gone(&self, p: &Profile, r: &Value) -> bool {
        if r[0].as_str() == Some(PACKAGE) {
            return r[1]
                .as_array()
                .is_none_or(|a| a.iter().all(|x| self.owned(p, x[0].as_str().unwrap_or(""))));
        }
        r[0].as_str()
            .is_some_and(|l| self.unique(l) && self.owned(p, l))
    }

    /// One reward from the box's contents, all parts when an Epic package comes up (`loot.pick_all`).
    pub fn pick_all(&self, p: &Profile, kind: &str, rng: &mut Random) -> Vec<(String, i64)> {
        let Some(b) = self.boxes.get(kind) else {
            return Vec::new();
        };
        let rows: Vec<Value> = b
            .get("reward")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if rows.is_empty() {
            return Vec::new();
        }
        let mut pool: Vec<&Value> = rows.iter().filter(|r| !self.gone(p, r)).collect();
        if pool.is_empty() {
            pool = rows.iter().filter(|r| !self.design(r)).collect();
        }
        if pool.is_empty() {
            return Vec::new();
        }
        let weights: Vec<f64> = pool.iter().map(|r| r[2].as_f64().unwrap_or(0.0)).collect();
        let row = rng.choices(&pool, &weights, 1)[0].clone();
        if row[0].as_str() == Some(PACKAGE) {
            return row[1]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|part| {
                    let loot = part[0].as_str()?;
                    if self.unique(loot) && self.owned(p, loot) {
                        None
                    } else {
                        Some((loot.to_string(), part[1].as_i64().unwrap_or(1)))
                    }
                })
                .collect();
        }
        let loot = row[0].as_str().unwrap_or("").to_string();
        let amount = match &row[1] {
            Value::Array(a) => rng.randint(
                a[0].as_i64().unwrap_or(1),
                a.get(1).and_then(Value::as_i64).unwrap_or(1),
            ),
            v => v.as_i64().unwrap_or(1),
        };
        vec![(loot, amount)]
    }

    /// The box's single reward (`loot.pick`).
    pub fn pick(&self, p: &Profile, kind: &str, rng: &mut Random) -> Option<(String, i64)> {
        self.pick_all(p, kind, rng).into_iter().next()
    }

    /// The key the box needs and its HUD code (`loot.key_line`).
    pub fn key(&self, kind: &str) -> Option<(String, Option<String>)> {
        let b = self.boxes.get(kind)?;
        Some((
            b.get("key")?.as_str()?.to_string(),
            b.get("code").and_then(Value::as_str).map(str::to_string),
        ))
    }

    /// The box types the map spawns (`loot.spawns`, without the calendar's active check).
    pub fn spawns(&self, map_name: &str) -> Vec<(String, i64)> {
        let Some(boxes) = self.boxes.as_object() else {
            return Vec::new();
        };
        boxes
            .iter()
            .filter(|(_, b)| {
                b.get("maps").and_then(Value::as_array).is_some_and(|ms| {
                    ms.iter()
                        .filter_map(Value::as_str)
                        .any(|m| map_name.starts_with(m))
                })
            })
            .filter_map(|(k, b)| Some((k.clone(), b.get("count")?.as_i64()?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn loot() -> Loot {
        Loot {
            boxes: json!({
                "PIRATE_BOOTY": {
                    "key": "resource_booty-key",
                    "code": "BK",
                    "count": 1,
                    "maps": ["5-"],
                    "reward": [
                        ["currency_credits", 100, 1.0],
                        ["package", [["resource_booty-key", 2], ["currency_uridium", 10]], 1.0]
                    ]
                }
            }),
            single: vec!["ship_".into(), "pet_designs_".into(), "drone_".into()],
            bl_repeat_uridium: 10_000,
        }
    }

    #[test]
    fn unique_rewards_are_recognised() {
        let l = loot();
        assert!(l.unique("ship_liberator"));
        assert!(l.unique("shipdesign_foo_design_1"));
        assert!(!l.unique("currency_credits"));
    }

    #[test]
    fn a_package_gives_all_its_parts() {
        let l = loot();
        let mut p = Profile::from_value(
            std::path::PathBuf::from("/tmp/loot-test.json"),
            json!({"pilot": {}, "ship": {}, "position": {}, "ships": {}, "items": {}}),
        );
        let mut rng = Random::default();
        // The weighted draw gives the credits row or the Epic package (all of its parts).
        for _ in 0..40 {
            let got = l.pick_all(&p, "PIRATE_BOOTY", &mut rng);
            assert!(got.len() == 1 || got.len() == 2, "unexpected draw: {got:?}");
            if got.len() == 2 {
                assert_eq!(got[0].0, "resource_booty-key");
                assert_eq!(got[1].0, "currency_uridium");
            }
        }
        p.d["ships"] = json!({"1": {"lootId": "ship_liberator", "designs": []}});
        assert!(l.owned(&p, "ship_liberator"));
    }

    #[test]
    fn the_key_and_its_code_are_read() {
        let l = loot();
        assert_eq!(
            l.key("PIRATE_BOOTY"),
            Some(("resource_booty-key".to_string(), Some("BK".to_string())))
        );
        assert_eq!(l.spawns("5-1"), vec![("PIRATE_BOOTY".to_string(), 1)]);
        assert!(l.spawns("1-1").is_empty());
    }
}
