//! Shared pieces of the LibreOrbit servers.
//!
//! * [`Layout`]: where the data, the CDN copy and the saves are (OpenOrbit's `paths.py`).
//! * [`pyjson`]: JSON written exactly like Python's `json.dumps` (the client and the panel read files and
//!   answers OpenOrbit wrote this way; keeping the same bytes keeps the comparisons exact).
//! * [`pyrepr`], [`xml`]: Python's `repr(bytes)` and `quoteattr`, used in logs and XML answers.
//! * [`Clock`], [`Rng`], [`GameEvent`], the ids: what a map and a session exchange.
//! * [`LogDir`]: the per-server log files (`HH:MM:SS text` lines).
//! * [`pytime`]: Python's naive local time (`datetime.fromtimestamp`, `timestamp()`), for the calendars.
//! * [`pyrandom`]: Python's `random` (same numbers for the same seed), for comparisons.
//! * [`settings`]: the game settings file (`settings.py`), the parts ported so far.

mod clock;
mod event;
mod ids;
mod layout;
mod logs;
pub mod pyjson;
pub mod pyrandom;
pub mod pyrepr;
pub mod pytime;
mod rng;
pub mod settings;
pub mod status_effects;
pub mod xml;

pub use clock::Clock;
pub use event::{BoxKind, GameEvent, KillerKind, OreKind, VictimKind};
pub use ids::{EntityId, MapId, PlayerId, SaveId};
pub use layout::{Layout, TEMPLATES};
pub use logs::LogDir;
pub use rng::Rng;

/// Python's `str.title()` for ASCII-ish identifiers: a letter is upper-cased after a non-letter, lower-cased otherwise.
pub fn py_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_cased = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            if prev_cased {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            prev_cased = true;
        } else {
            out.push(c);
            prev_cased = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn title() {
        assert_eq!(super::py_title("goliath"), "Goliath");
        assert_eq!(super::py_title("g-champion"), "G-Champion");
        assert_eq!(super::py_title("abc2def_x"), "Abc2Def_X");
    }
}
