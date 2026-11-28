//! The clock injected into the simulation, so a scenario can be replayed at a fixed instant.

use std::time::{SystemTime, UNIX_EPOCH};

/// A clock: the system's, or a fixed instant for tests and replays.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    fixed: Option<f64>,
}

impl Clock {
    /// The system clock (seconds since the Unix epoch, with fractions).
    pub fn system() -> Clock {
        Clock { fixed: None }
    }

    /// A clock stopped at `seconds` since the Unix epoch.
    pub fn fixed(seconds: f64) -> Clock {
        Clock {
            fixed: Some(seconds),
        }
    }

    /// The current instant, in OpenOrbit's units: seconds since the epoch (`time.time()`).
    pub fn now(&self) -> f64 {
        self.fixed.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0)
        })
    }
}

impl Default for Clock {
    fn default() -> Self {
        Clock::system()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fixed_clock_does_not_move() {
        let clock = super::Clock::fixed(1_700_000_000.5);
        assert_eq!(clock.now(), 1_700_000_000.5);
        assert_eq!(clock.now(), 1_700_000_000.5);
    }

    #[test]
    fn system_clock_is_positive() {
        assert!(super::Clock::system().now() > 0.0);
    }
}
