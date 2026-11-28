//! Aliens: their kinds, their state on a map and their wandering.

use crate::Pos;
use crate::mover::Mover;
use crate::msg::RewardDelta;
use lo_core::EntityId;

/// An alien's kind, as the map data describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct AlienKind {
    pub name: String,
    pub hp: i64,
    pub speed: f64,
    pub damage: i64,
    /// What killing one gives the player.
    pub reward: RewardDelta,
}

impl AlienKind {
    /// A simple alien for tests and the skeleton.
    pub fn simple(name: &str, hp: i64, reward: RewardDelta) -> AlienKind {
        AlienKind {
            name: name.to_string(),
            hp,
            speed: 100.0,
            damage: 50,
            reward,
        }
    }
}

/// An alien on the map.
pub struct AlienEntity {
    pub id: EntityId,
    pub kind: AlienKind,
    pub hp: i64,
    pub mover: Mover,
    /// When the alien chooses its next destination (`next_think`, in seconds).
    pub next_think: f64,
    /// When the alien may fire again.
    pub next_shot: f64,
}

impl AlienEntity {
    pub fn pos(&self, now: f64) -> Pos {
        let (x, y) = self.mover.pos(now);
        Pos::new(x, y)
    }

    /// `alien.think`: wander to a nearby point every few seconds.
    pub fn think(&mut self, now: f64, rng: &mut lo_core::Rng, w: f64, h: f64) {
        if now < self.next_think {
            return;
        }
        let (x, y) = self.mover.pos(now);
        let tx = (x + rng.uniform(-400.0, 400.0)).clamp(0.0, w);
        let ty = (y + rng.uniform(-400.0, 400.0)).clamp(0.0, h);
        self.mover.go(tx, ty, self.kind.speed, now, Some((x, y)));
        self.next_think = now + rng.uniform(2.0, 6.0);
    }
}
