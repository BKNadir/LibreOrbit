//! Boxes and ores: what a player collects on a map.

use crate::Pos;
use crate::msg::RewardDelta;
use crate::state::MapState;
use lo_core::{BoxKind, EntityId, GameEvent, OreKind, PlayerId};

/// A collectable box.
pub struct BoxEntity {
    pub id: EntityId,
    pub pos: Pos,
    pub kind: BoxKind,
    /// What it gives (a real draw comes with `loot.py`'s tables; the skeleton uses a fixed reward).
    pub reward: RewardDelta,
}

/// An ore field.
pub struct OreEntity {
    pub id: EntityId,
    pub pos: Pos,
    pub kind: OreKind,
    pub amount: u32,
}

impl MapState {
    /// Collects a box next to the player; `None` when it is too far or already gone.
    pub fn collect_box(
        &mut self,
        player: PlayerId,
        target: EntityId,
        now: f64,
    ) -> Option<RewardDelta> {
        let p = self.pos_of(player, now)?;
        let b = self.boxes.get(&target)?;
        if b.pos.distance(p) > crate::VIEW_RADIUS.min(600.0) {
            return None;
        }
        let b = self.boxes.remove(&target)?;
        self.events.push(GameEvent::BoxCollected {
            by: player,
            kind: b.kind.clone(),
        });
        self.reward(player, b.reward.clone());
        Some(b.reward)
    }

    /// Mines an ore field; returns the amount taken.
    pub fn collect_ore(&mut self, player: PlayerId, target: EntityId, now: f64) -> Option<u32> {
        let p = self.pos_of(player, now)?;
        let o = self.ores.get(&target)?;
        if o.pos.distance(p) > crate::VIEW_RADIUS.min(600.0) {
            return None;
        }
        let o = self.ores.remove(&target)?;
        self.events.push(GameEvent::OreMined {
            by: player,
            ore: o.kind.clone(),
            amount: o.amount,
        });
        let mut delta = RewardDelta::default();
        delta
            .items
            .push((format!("ore:{:?}", o.kind), o.amount as i64));
        self.reward(player, delta);
        Some(o.amount)
    }
}
