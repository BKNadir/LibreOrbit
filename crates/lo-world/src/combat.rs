//! Combat: a weapon damages an alien; at zero HP the alien dies and its reward is sent to the killer.

use crate::Pos;
use crate::state::MapState;
use lo_core::{EntityId, PlayerId};

/// The weapon used for one attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub damage: i64,
    pub range: f64,
    /// Seconds before the same weapon can fire again.
    pub cooldown: f64,
}

impl Default for Weapon {
    fn default() -> Self {
        Weapon {
            damage: 100,
            range: 700.0,
            cooldown: 0.5,
        }
    }
}

/// The outcome of an attack.
#[derive(Clone, Debug, PartialEq)]
pub enum AttackResult {
    /// The target lost `damage` HP but survives.
    Hit { damage: i64, hp_left: i64 },
    /// The target died; its reward went to the killer.
    Killed { damage: i64 },
    /// The target is out of the weapon's range.
    OutOfRange,
    /// The target does not exist (or is not an alien).
    NoTarget,
    /// The weapon is still cooling down.
    CoolingDown,
}

impl MapState {
    /// Applies one shot at an alien `target` (the player's ship is at `from`).
    pub fn attack(
        &mut self,
        player: PlayerId,
        target: EntityId,
        weapon: &Weapon,
        now: f64,
    ) -> AttackResult {
        let Some(shooter_pos) = self.pos_of(player, now) else {
            return AttackResult::NoTarget;
        };
        if !self.cooldown_ready(player, weapon, now) {
            return AttackResult::CoolingDown;
        }
        let Some(alien) = self.aliens.get(&target) else {
            return AttackResult::NoTarget;
        };
        if alien.pos(now).distance(shooter_pos) > weapon.range {
            return AttackResult::OutOfRange;
        }
        let damage = weapon.damage.max(0);
        let hp_left = alien.hp - damage;
        if hp_left > 0 {
            if let Some(a) = self.aliens.get_mut(&target) {
                a.hp = hp_left;
            }
            self.mark_fired(player, weapon, now);
            return AttackResult::Hit { damage, hp_left };
        }
        let Some(dead) = self.aliens.remove(&target) else {
            return AttackResult::NoTarget;
        };
        self.mark_fired(player, weapon, now);
        self.events.push(lo_core::GameEvent::Kill {
            by: player,
            victim: lo_core::VictimKind::Alien(dead.kind.name.clone()),
            map: self.map_id,
        });
        self.reward(player, dead.kind.reward.clone());
        AttackResult::Killed { damage }
    }

    /// The aliens a ship can see.
    pub fn aliens_in_view(&self, player: PlayerId, now: f64) -> Vec<(EntityId, Pos, i64)> {
        let Some(p) = self.pos_of(player, now) else {
            return Vec::new();
        };
        self.aliens
            .values()
            .map(|a| (a.id, a.pos(now), a.hp))
            .filter(|(_, pos, _)| pos.distance(p) <= crate::VIEW_RADIUS)
            .collect()
    }
}
