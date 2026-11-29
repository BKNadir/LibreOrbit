//! What a session and a map exchange: commands into the map, messages out of it.

use crate::Pos;
use lo_core::{EntityId, MapId, PlayerId};
use serde_json::Value;

/// A packet ready for the client: the class and its fields (the session encodes it).
#[derive(Clone, Debug, PartialEq)]
pub struct OutPacket {
    pub class: &'static str,
    pub data: Value,
}

/// A change to the player's profile computed by a map; the session applies it (a map never writes a profile).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RewardDelta {
    pub credits: i64,
    pub uridium: i64,
    pub experience: i64,
    pub honor: i64,
    pub items: Vec<(String, i64)>,
}

/// A message from a map to one of its sessions.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionMsg {
    Packets(Vec<OutPacket>),
    /// The game events of this tick for the player; the session feeds its progression systems.
    Events(Vec<lo_core::GameEvent>),
    Reward(RewardDelta),
    ChangeMap {
        to: MapId,
        at: Pos,
    },
    Died {
        killer: Option<EntityId>,
    },
    /// The ship's values after an alien's hit; the session writes them to the profile.
    Damaged {
        hp: i64,
        shield: i64,
    },
}

/// The state of a ship as a session hands it to a map (entering or after an equipment change).
#[derive(Clone, Debug, PartialEq)]
pub struct ShipSnapshot {
    pub player: PlayerId,
    pub name: String,
    pub map: MapId,
    pub pos: Pos,
    pub speed: f64,
    pub hp: i64,
    pub shield: i64,
    pub faction: i32,
}

/// A command from a session to a map.
#[derive(Debug)]
pub enum MapCmd {
    Join {
        ship: ShipSnapshot,
        out: tokio::sync::mpsc::UnboundedSender<SessionMsg>,
    },
    Leave {
        player: PlayerId,
    },
    Move {
        player: PlayerId,
        to: Pos,
        /// The position the client says it starts from (`MoveRequest.positionX/Y`).
        from: Option<Pos>,
    },
    Attack {
        player: PlayerId,
        target: EntityId,
        weapon: crate::combat::Weapon,
    },
    Collect {
        player: PlayerId,
        target: EntityId,
    },
    /// The combat values from the game data (view distance, alien range), sent before `Join`.
    Configure {
        sight: f64,
        harvest: f64,
    },
    SpawnAlien {
        kind: crate::alien::AlienKind,
        pos: Pos,
    },
    /// An alien with an id chosen by the caller (the world's own ids, so the client's targets match).
    AddAlien {
        id: EntityId,
        kind: crate::alien::AlienKind,
        pos: Pos,
    },
    UsePortal {
        player: PlayerId,
        portal: EntityId,
    },
    Damage {
        player: PlayerId,
        amount: i64,
    },
    Repair {
        player: PlayerId,
    },
    ReloadShip {
        ship: ShipSnapshot,
    },
}
