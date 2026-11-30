//! Radiation outside the map boundary (`world.py`'s `radiation_tick`): 1 % of the hull per second at first, rising
//! to 5 %, times the panel's `radiation` multiplier.

use serde_json::Value;

/// `npc.json`'s combat block: `radiation_percent` and `radiation_increase_sec`.
#[derive(Clone, Copy, Debug)]
pub struct RadiationCfg {
    pub percent: (f64, f64),
    pub increase_sec: f64,
}

impl Default for RadiationCfg {
    fn default() -> Self {
        RadiationCfg {
            percent: (0.01, 0.05),
            increase_sec: 10.0,
        }
    }
}

impl RadiationCfg {
    /// Reads the block, keeping OpenOrbit's defaults (1 % to 5 %, one step every 10 s).
    pub fn load(combat: &Value) -> RadiationCfg {
        let d = RadiationCfg::default();
        let p = combat.get("radiation_percent").and_then(Value::as_array);
        RadiationCfg {
            percent: (
                p.and_then(|a| a.first())
                    .and_then(Value::as_f64)
                    .unwrap_or(d.percent.0),
                p.and_then(|a| a.get(1))
                    .and_then(Value::as_f64)
                    .unwrap_or(d.percent.1),
            ),
            increase_sec: combat
                .get("radiation_increase_sec")
                .and_then(Value::as_f64)
                .unwrap_or(d.increase_sec)
                .max(1.0),
        }
    }

    /// `pct`: the hull share for a radiation that started `elapsed` seconds ago, times the panel's multiplier.
    pub fn percent(&self, elapsed: f64, multiplier: f64) -> f64 {
        let steps = (elapsed / self.increase_sec).trunc() as i64;
        let lo = self.percent.0;
        let hi = self.percent.1;
        (lo * (1.0 + steps as f64)).min(hi) * multiplier
    }

    /// `damage`: `int(hitMax * pct)`.
    pub fn damage(&self, hit_max: i64, elapsed: f64, multiplier: f64) -> i64 {
        (hit_max.max(0) as f64 * self.percent(elapsed, multiplier)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_rises_and_stops_at_the_cap() {
        let c = RadiationCfg::default();
        for (elapsed, mult, want) in [
            (0.0, 1.0, 0.01),
            (9.9, 1.0, 0.01),
            (10.0, 1.0, 0.02),
            (40.0, 1.0, 0.05),
            (1000.0, 1.0, 0.05),
            (10.0, 2.0, 0.04),
        ] {
            assert!(
                (c.percent(elapsed, mult) - want).abs() < 1e-12,
                "{elapsed}s x{mult}: {} != {want}",
                c.percent(elapsed, mult)
            );
        }
        assert_eq!(c.damage(10_000, 10.0, 1.0), 200);
    }
}
