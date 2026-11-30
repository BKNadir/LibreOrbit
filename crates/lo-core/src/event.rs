//! The game events a map publishes; the progression systems (quests, achievements, passes, tips) consume them.
//!
//! A map never calls a quest or an achievement directly: it emits a [`GameEvent`] and the player's session applies
//! every progression subscriber in order (quests, achievements, passes, tips).

use crate::ids::{EntityId, MapId, PlayerId};

/// What was killed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VictimKind {
    /// An alien: its client id (`npc.json`'s `npc_id`) and its name.
    Alien {
        npc: i64,
        name: String,
    },
    Player(PlayerId),
    Pet(PlayerId),
    Station,
}

/// What kind of box was collected.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BoxKind {
    Normal,
    Event(String),
}

/// The ore mined.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OreKind {
    Ore(String),
    Palladium,
}

/// Who caused a death.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum KillerKind {
    Player(PlayerId),
    Alien(String),
    Radiation,
    Map,
}

/// Something that happened in a map, published for the progression systems.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum GameEvent {
    Kill {
        by: PlayerId,
        victim: VictimKind,
        map: MapId,
    },
    BoxCollected {
        by: PlayerId,
        kind: BoxKind,
    },
    OreMined {
        by: PlayerId,
        ore: OreKind,
        amount: u32,
    },
    PortalUsed {
        by: PlayerId,
        from: MapId,
        to: MapId,
    },
    Died {
        player: PlayerId,
        by: Option<KillerKind>,
    },
    ItemBought {
        by: PlayerId,
        item: String,
    },
    PlayTime {
        player: PlayerId,
        seconds: u32,
    },
    /// A damage was dealt (`by` hit `victim` for `damage`).
    Damage {
        by: PlayerId,
        victim: EntityId,
        damage: i64,
    },
    /// A quest was completed (`quest.py`'s `complete`): the session feeds it back to the bus so the rank counters
    /// and the achievements see it, as `p.ach('quest', id=…)` does.
    QuestCompleted {
        player: PlayerId,
        quest: i64,
    },
}
