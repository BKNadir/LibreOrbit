//! Linear movement, OpenOrbit's `Mover`: the position is interpolated between the start and the target.

/// The client plays every movement in 1.05 times the sent duration (`world.CLIENT_TWEEN`).
pub const CLIENT_TWEEN: f64 = 1.05;

/// A straight movement from the current position to a target.
#[derive(Clone, Debug)]
pub struct Mover {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub t0: f64,
    pub t1: f64,
}

impl Mover {
    /// A ship standing still at `(x, y)`.
    pub fn new(x: f64, y: f64) -> Mover {
        Mover {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
            t0: 0.0,
            t1: 0.0,
        }
    }

    /// The position at `now`.
    pub fn pos(&self, now: f64) -> (f64, f64) {
        if now >= self.t1 || self.t1 <= self.t0 {
            return (self.x1, self.y1);
        }
        let f = (now - self.t0) / (self.t1 - self.t0);
        (
            self.x0 + (self.x1 - self.x0) * f,
            self.y0 + (self.y1 - self.y0) * f,
        )
    }

    /// Starts a movement and returns its duration for the client (ms), as `world.Mover.go`.
    pub fn go(&mut self, x: f64, y: f64, speed: f64, now: f64, start: Option<(f64, f64)>) -> i64 {
        let (sx, sy) = start.unwrap_or_else(|| self.pos(now));
        let d = (x - sx).hypot(y - sy);
        let stop = d / speed.max(1.0);
        *self = Mover {
            x0: sx,
            y0: sy,
            x1: x,
            y1: y,
            t0: now,
            t1: now + stop * CLIENT_TWEEN,
        };
        (stop * 1000.0) as i64
    }

    /// Stops at the current position (`world.stop_npc_motion`).
    pub fn stop(&mut self, now: f64) {
        let (x, y) = self.pos(now);
        *self = Mover::new(x, y);
    }

    /// The remaining time of an ongoing movement (`timeToTarget`, ms).
    pub fn ms_left(&self, now: f64) -> i64 {
        ((self.t1 - now) / CLIENT_TWEEN * 1000.0) as i64
    }
}
