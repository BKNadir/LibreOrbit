//! Deep Space Echoes (`echoes.py`), first refusals: a ship selection that is empty (or wrong) and a ship that cannot
//! be used for the run. The hall, the level list and the run come next.

use crate::bundles::Msg;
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
            "ExpeditionSelectShipRequest" | "ExpeditionActivateShipRequest"
        )
    }

    pub fn handle(&self, name: &str, shop: &Shop, f: &Value) -> Vec<Msg> {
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
