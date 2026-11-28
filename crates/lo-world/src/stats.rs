//! The ship's values (`ShipStats`), computed once when the player enters a map or changes equipment.
//!
//! The session computes them from the profile and the shop's data; the map only receives the result in its
//! [`ShipSnapshot`](crate::ShipSnapshot), so the game rules and the simulation stay apart.

/// The values a map needs about a ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipStats {
    pub hp: i64,
    pub shield: i64,
    pub speed: f64,
    /// The laser's damage before the target's bonuses.
    pub damage: i64,
    /// The laser's range, in map units.
    pub range: f64,
}

/// The raw values the session reads from the profile and the data, before the common multipliers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipStatsInput {
    pub base_hp: f64,
    pub base_shield: f64,
    pub base_speed: f64,
    pub base_damage: f64,
    /// The equipment's bonuses (additive ratios, e.g. 0.1 = +10 %).
    pub hp_bonus: f64,
    pub shield_bonus: f64,
    pub speed_bonus: f64,
    pub damage_bonus: f64,
    /// The panel's multipliers and the ship's own factors (multiplicative).
    pub hp_factor: f64,
    pub shield_factor: f64,
    pub speed_factor: f64,
    pub damage_factor: f64,
    /// The client's caps (`client_items.json`), applied last.
    pub max_hp: i64,
    pub max_shield: i64,
    pub max_speed: f64,
}

impl Default for ShipStatsInput {
    fn default() -> Self {
        ShipStatsInput {
            base_hp: 1.0,
            base_shield: 1.0,
            base_speed: 1.0,
            base_damage: 1.0,
            hp_bonus: 0.0,
            shield_bonus: 0.0,
            speed_bonus: 0.0,
            damage_bonus: 0.0,
            hp_factor: 1.0,
            shield_factor: 1.0,
            speed_factor: 1.0,
            damage_factor: 1.0,
            max_hp: i64::MAX,
            max_shield: i64::MAX,
            max_speed: f64::MAX,
        }
    }
}

impl ShipStats {
    /// The values the map uses; the client's caps are applied last, as `apply_stats` does.
    pub fn compute(i: &ShipStatsInput) -> ShipStats {
        let hp = (i.base_hp * (1.0 + i.hp_bonus) * i.hp_factor).round() as i64;
        let shield = (i.base_shield * (1.0 + i.shield_bonus) * i.shield_factor).round() as i64;
        let speed = (i.base_speed * (1.0 + i.speed_bonus) * i.speed_factor).max(1.0);
        let damage = (i.base_damage * (1.0 + i.damage_bonus) * i.damage_factor).round() as i64;
        ShipStats {
            hp: hp.clamp(1, i.max_hp),
            shield: shield.clamp(0, i.max_shield),
            speed: speed.min(i.max_speed),
            damage: damage.max(1),
            range: 700.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonuses_multiply_and_caps_apply() {
        let i = ShipStatsInput {
            base_hp: 1000.0,
            base_shield: 500.0,
            base_speed: 300.0,
            base_damage: 100.0,
            hp_bonus: 0.1,
            speed_factor: 2.0,
            max_speed: 400.0,
            ..ShipStatsInput::default()
        };
        let s = ShipStats::compute(&i);
        assert_eq!(s.hp, 1100);
        assert_eq!(s.shield, 500);
        assert_eq!(s.speed, 400.0);
        assert_eq!(s.damage, 100);
    }
}
