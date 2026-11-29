//! Boxes, ores and mines: what a player collects on a map and what the client sees.

use crate::Pos;
use crate::msg::{OutPacket, RewardDelta};
use crate::state::MapState;
use lo_core::{BoxKind, EntityId, GameEvent, OreKind, PlayerId};

/// A collectable box. `hash` is the client's `AddBoxCommand` key (and the `CollectBoxRequest` one).
pub struct BoxEntity {
    pub id: EntityId,
    pub hash: String,
    /// The client's `boxType`.
    pub tip: String,
    pub pos: Pos,
    pub kind: BoxKind,
    /// What it gives when the skeleton collects it directly; the session computes the real loot.
    pub reward: RewardDelta,
    /// When it disappears (0 lifetime: never).
    pub end_time: Option<f64>,
}

/// An ore field.
pub struct OreEntity {
    pub id: EntityId,
    pub hash: String,
    /// The client's `oreType.typeValue`.
    pub type_id: i64,
    pub pos: Pos,
    pub kind: OreKind,
    pub amount: u32,
}

/// A mine of a mine field (a client object; it is not simulated).
pub struct MineEntity {
    pub hash: String,
    pub type_id: i64,
    pub pos: Pos,
}

fn remove_collectable(hash: &str, collected: bool) -> OutPacket {
    OutPacket {
        class: "RemoveCollectableCommand",
        data: serde_json::json!({"collected": collected, "hash": hash}),
    }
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
        let hash = b.hash.clone();
        let reward = b.reward.clone();
        if b.pos.distance(p) > self.harvest.max(0.0) {
            return None;
        }
        self.take_box(player, &hash, now)?;
        // The skeleton's fixed reward (the session computes the real loot on `TakeBox`).
        self.reward(player, reward.clone());
        Some(reward)
    }

    /// Mines an ore field; returns the amount taken.
    pub fn collect_ore(&mut self, player: PlayerId, target: EntityId, now: f64) -> Option<u32> {
        let p = self.pos_of(player, now)?;
        let o = self.ores.get(&target)?;
        let hash = o.hash.clone();
        let amount = o.amount;
        if o.pos.distance(p) > self.harvest.max(0.0) {
            return None;
        }
        self.remove_ore(player, &hash);
        Some(amount)
    }

    /// The box's type if it is within the reach (`BoxCheck`: the box stays).
    pub fn box_check(&self, player: PlayerId, hash: &str, now: f64) -> Option<String> {
        let p = self.pos_of(player, now)?;
        let b = self.boxes.values().find(|b| b.hash == hash)?;
        (b.pos.distance(p) <= self.harvest.max(0.0)).then(|| b.tip.clone())
    }

    /// Takes a box within the reach: removes it, tells the client and returns its type.
    pub fn take_box(&mut self, player: PlayerId, hash: &str, now: f64) -> Option<String> {
        let p = self.pos_of(player, now)?;
        let id = self
            .boxes
            .values()
            .find(|b| b.hash == hash && b.pos.distance(p) <= self.harvest.max(0.0))
            .map(|b| b.id)?;
        let b = self.boxes.remove(&id)?;
        self.events.push(GameEvent::BoxCollected {
            by: player,
            kind: b.kind.clone(),
        });
        self.send_packets(player, vec![remove_collectable(hash, true)]);
        Some(b.tip)
    }

    /// Mines an ore within the reach: removes it, tells the client and returns its type.
    pub fn harvest_ore(&mut self, player: PlayerId, hash: &str, now: f64) -> Option<i64> {
        let p = self.pos_of(player, now)?;
        let id = self
            .ores
            .values()
            .find(|o| o.hash == hash && o.pos.distance(p) <= self.harvest.max(0.0))
            .map(|o| o.id)?;
        let o = self.ores.remove(&id)?;
        self.events.push(GameEvent::OreMined {
            by: player,
            ore: o.kind.clone(),
            amount: o.amount,
        });
        self.send_packets(player, vec![remove_collectable(hash, true)]);
        Some(o.type_id)
    }

    /// Removes an ore with its client notice (used by `collect_ore`).
    fn remove_ore(&mut self, player: PlayerId, hash: &str) {
        if let Some(id) = self.ores.values().find(|o| o.hash == hash).map(|o| o.id)
            && let Some(o) = self.ores.remove(&id)
        {
            self.events.push(GameEvent::OreMined {
                by: player,
                ore: o.kind.clone(),
                amount: o.amount,
            });
            self.send_packets(player, vec![remove_collectable(hash, true)]);
        }
    }
}
