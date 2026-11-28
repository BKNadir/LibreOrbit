//! Battle Pass (`battle_pass.py`), first part: without a running pass the three requests answer nothing, and the
//! filter is only stored when a pass exists. The pass itself (login, progress, rewards, key exchange) comes next.

use crate::bundles::Msg;
use lo_save::Profile;
use serde_json::Value;

#[derive(Default)]
pub struct BattlePass;

impl BattlePass {
    pub fn new() -> BattlePass {
        BattlePass
    }

    /// `handle`: `BattlePassCollectRequest`, `BattlePassKeyExchangeRequest`, `BattlePassSetFilterRequest`.
    /// With no `battle_pass` in the profile the fork answers nothing and writes nothing; otherwise the pass is not
    /// ported yet (`None`).
    pub fn handle(&self, name: &str, f: &Value, p: &mut Profile) -> Option<Vec<Msg>> {
        let _ = f;
        if !matches!(
            name,
            "BattlePassCollectRequest"
                | "BattlePassKeyExchangeRequest"
                | "BattlePassSetFilterRequest"
        ) {
            return None;
        }
        if p.d.get("battle_pass").is_none() {
            return Some(Vec::new());
        }
        None
    }
}
