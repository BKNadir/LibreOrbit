//! One map's state, owned by its task: the ships present, their movements and who sees whom.

use crate::Pos;
use crate::alien::{AlienEntity, AlienKind};
use crate::loot::{BoxEntity, OreEntity};
use crate::mover::Mover;
use crate::msg::{OutPacket, SessionMsg, ShipSnapshot};
use lo_core::{EntityId, GameEvent, MapId, PlayerId};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc::UnboundedSender;

/// How far a ship sees another one (the client's view distance, in map units).
pub const VIEW_RADIUS: f64 = 1500.0;

/// A ship on the map.
pub struct ShipEntity {
    pub id: EntityId,
    pub player: PlayerId,
    pub name: String,
    pub faction: i32,
    pub speed: f64,
    pub hp: i64,
    pub shield: i64,
    pub mover: Mover,
    out: UnboundedSender<SessionMsg>,
}

impl ShipEntity {
    fn pos(&self, now: f64) -> Pos {
        let (x, y) = self.mover.pos(now);
        Pos::new(x, y)
    }

    fn create_packet(&self, now: f64) -> OutPacket {
        let p = self.pos(now);
        OutPacket {
            class: "ShipCreateCommand",
            data: json!({
                "userId": self.id.0,
                "playerId": self.player.0,
                "userName": self.name,
                "factionId": self.faction,
                "x": p.x as i64,
                "y": p.y as i64,
                "hp": self.hp,
                "shield": self.shield,
            }),
        }
    }
}

/// The state of one map. Only its task touches it.
pub struct MapState {
    pub map_id: MapId,
    pub tick: u64,
    /// Events produced since the last tick; the map task publishes them.
    pub events: Vec<GameEvent>,
    /// The map's random source (aliens, loot).
    pub rng: lo_core::Rng,
    ships: HashMap<EntityId, ShipEntity>,
    by_player: HashMap<PlayerId, EntityId>,
    /// The aliens on the map.
    pub(crate) aliens: HashMap<EntityId, AlienEntity>,
    /// The boxes to collect.
    pub(crate) boxes: HashMap<EntityId, BoxEntity>,
    /// The ore fields.
    pub(crate) ores: HashMap<EntityId, OreEntity>,
    /// When each player may fire again.
    fired: HashMap<PlayerId, f64>,
    /// Ordered pairs `(a, b)`: `a` sees `b`. Kept so only the changes are sent.
    visible: HashSet<(EntityId, EntityId)>,
    next_entity: u64,
}

impl MapState {
    pub fn new(map_id: MapId) -> MapState {
        MapState {
            map_id,
            tick: 0,
            events: Vec::new(),
            rng: lo_core::Rng::seeded(0),
            ships: HashMap::new(),
            by_player: HashMap::new(),
            aliens: HashMap::new(),
            boxes: HashMap::new(),
            ores: HashMap::new(),
            fired: HashMap::new(),
            visible: HashSet::new(),
            next_entity: 1,
        }
    }

    /// How many ships are on the map.
    pub fn len(&self) -> usize {
        self.ships.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ships.is_empty()
    }

    pub fn ships(&self) -> impl Iterator<Item = &ShipEntity> {
        self.ships.values()
    }

    pub fn ship(&self, player: PlayerId) -> Option<&ShipEntity> {
        self.by_player
            .get(&player)
            .and_then(|id| self.ships.get(id))
    }

    pub fn pos_of(&self, player: PlayerId, now: f64) -> Option<Pos> {
        self.ship(player).map(|s| s.pos(now))
    }

    /// A player enters the map (or comes back with a new snapshot).
    pub fn join(&mut self, ship: ShipSnapshot, out: UnboundedSender<SessionMsg>) -> EntityId {
        self.leave(ship.player);
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        let mover = Mover::new(ship.pos.x, ship.pos.y);
        self.ships.insert(
            id,
            ShipEntity {
                id,
                player: ship.player,
                name: ship.name,
                faction: ship.faction,
                speed: ship.speed,
                hp: ship.hp,
                shield: ship.shield,
                mover,
                out,
            },
        );
        self.by_player.insert(ship.player, id);
        self.refresh_visibility(0.0);
        id
    }

    /// Applies a new snapshot (equipment changed): keeps the position, updates the values.
    pub fn reload(&mut self, ship: ShipSnapshot) {
        let Some(id) = self.by_player.get(&ship.player).copied() else {
            return;
        };
        if let Some(e) = self.ships.get_mut(&id) {
            e.name = ship.name;
            e.speed = ship.speed;
            e.hp = ship.hp;
            e.shield = ship.shield;
            e.faction = ship.faction;
        }
    }

    /// A player leaves the map; the others stop seeing it.
    pub fn leave(&mut self, player: PlayerId) {
        let Some(id) = self.by_player.remove(&player) else {
            return;
        };
        self.ships.remove(&id);
        self.visible.retain(|(a, b)| *a != id && *b != id);
        let packet = OutPacket {
            class: "ShipRemoveCommand",
            data: json!({"userId": id.0}),
        };
        for s in self.ships.values() {
            let _ = s.out.send(SessionMsg::Packets(vec![packet.clone()]));
        }
    }

    /// Starts a movement and tells the ships that see the mover.
    pub fn move_ship(&mut self, player: PlayerId, to: Pos, now: f64) -> Option<i64> {
        let id = *self.by_player.get(&player)?;
        let (speed, seen_by) = {
            let ship = self.ships.get(&id)?;
            let seen = self
                .visible
                .iter()
                .filter(|(a, b)| *b == id && *a != id)
                .map(|(a, _)| *a)
                .collect::<Vec<_>>();
            (ship.speed, seen)
        };
        let ms = self
            .ships
            .get_mut(&id)?
            .mover
            .go(to.x, to.y, speed, now, None);
        let packet = OutPacket {
            class: "MoveCommand",
            data: json!({
                "userId": id.0,
                "x": to.x as i64,
                "y": to.y as i64,
                "timeToTarget": ms,
            }),
        };
        for other in seen_by {
            if let Some(s) = self.ships.get(&other) {
                let _ = s.out.send(SessionMsg::Packets(vec![packet.clone()]));
            }
        }
        Some(ms)
    }

    /// Adds an alien to the map.
    pub fn spawn_alien(&mut self, kind: AlienKind, pos: Pos) -> EntityId {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        self.aliens.insert(
            id,
            AlienEntity {
                id,
                hp: kind.hp,
                kind,
                mover: Mover::new(pos.x, pos.y),
                next_think: 0.0,
            },
        );
        id
    }

    /// Adds a box to the map.
    pub fn spawn_box(&mut self, pos: Pos, reward: crate::msg::RewardDelta) -> EntityId {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        self.boxes.insert(
            id,
            BoxEntity {
                id,
                pos,
                kind: lo_core::BoxKind::Normal,
                reward,
            },
        );
        id
    }

    /// Adds an ore field to the map.
    pub fn spawn_ore(&mut self, pos: Pos, kind: lo_core::OreKind, amount: u32) -> EntityId {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        self.ores.insert(
            id,
            OreEntity {
                id,
                pos,
                kind,
                amount,
            },
        );
        id
    }

    /// Sends a reward to a player's session (a map never writes the profile itself).
    pub(crate) fn reward(&mut self, player: PlayerId, delta: crate::msg::RewardDelta) {
        if let Some(id) = self.by_player.get(&player) {
            if let Some(ship) = self.ships.get(id) {
                let _ = ship.out.send(SessionMsg::Reward(delta));
            }
        }
    }

    /// Whether a weapon may fire now.
    pub(crate) fn cooldown_ready(
        &self,
        player: PlayerId,
        weapon: &crate::combat::Weapon,
        now: f64,
    ) -> bool {
        self.fired
            .get(&player)
            .is_none_or(|t| now >= *t + weapon.cooldown)
    }

    /// Records the shot.
    pub(crate) fn mark_fired(
        &mut self,
        player: PlayerId,
        _weapon: &crate::combat::Weapon,
        now: f64,
    ) {
        self.fired.insert(player, now);
    }

    /// One tick: the aliens move, then who sees whom is updated.
    pub fn step(&mut self, now: f64) {
        self.tick += 1;
        let ids: Vec<EntityId> = self.aliens.keys().copied().collect();
        for id in ids {
            if let Some(a) = self.aliens.get_mut(&id) {
                a.think(now, &mut self.rng, 20000.0, 20000.0);
            }
        }
        self.refresh_visibility(now);
    }

    /// Sends only the visibility changes since the last call.
    pub fn refresh_visibility(&mut self, now: f64) {
        let ships: Vec<(EntityId, Pos)> = self.ships.values().map(|s| (s.id, s.pos(now))).collect();
        let mut current = HashSet::new();
        for (i, (a, pa)) in ships.iter().enumerate() {
            for (b, pb) in ships.iter().skip(i + 1) {
                if pa.distance(*pb) <= VIEW_RADIUS {
                    current.insert((*a, *b));
                    current.insert((*b, *a));
                }
            }
        }
        for pair in current.difference(&self.visible) {
            let (a, b) = *pair;
            if let (Some(observer), Some(seen)) = (self.ships.get(&a), self.ships.get(&b)) {
                let _ = observer
                    .out
                    .send(SessionMsg::Packets(vec![seen.create_packet(now)]));
            }
        }
        for pair in self.visible.difference(&current) {
            let (a, b) = *pair;
            if let Some(observer) = self.ships.get(&a) {
                let packet = OutPacket {
                    class: "ShipRemoveCommand",
                    data: json!({"userId": b.0}),
                };
                let _ = observer.out.send(SessionMsg::Packets(vec![packet]));
            }
        }
        self.visible = current;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_pairs_are_symmetric() {
        let mut m = MapState::new(1);
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        let (b_tx, _b_rx) = tokio::sync::mpsc::unbounded_channel();
        let mk = |p: PlayerId, x: f64| ShipSnapshot {
            player: p,
            name: format!("p{}", p.0),
            map: 1,
            pos: Pos::new(x, 0.0),
            speed: 300.0,
            hp: 1000,
            shield: 1000,
            faction: 0,
        };
        m.join(mk(PlayerId(1), 0.0), a_tx);
        m.join(mk(PlayerId(2), 100.0), b_tx);
        assert!(m.visible.contains(&(EntityId(1), EntityId(2))));
        assert!(m.visible.contains(&(EntityId(2), EntityId(1))));
    }

    #[test]
    fn a_command_applies_a_move() {
        let mut m = MapState::new(1);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        m.join(
            ShipSnapshot {
                player: PlayerId(7),
                name: "p".into(),
                map: 1,
                pos: Pos::new(0.0, 0.0),
                speed: 100.0,
                hp: 1,
                shield: 1,
                faction: 0,
            },
            tx,
        );
        let ms = m.move_ship(PlayerId(7), Pos::new(100.0, 0.0), 0.0).unwrap();
        assert_eq!(ms, 1000);
    }
}
