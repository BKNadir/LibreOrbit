//! Stable identifiers shared by the crates.
//!
//! Map ids are the integers of the data (`maps.json`); players, entities and saves get their own newtypes so a
//! mix-up is a compile error rather than a wrong message.

use std::fmt;

/// A map's id, as in the data (`maps.json`).
pub type MapId = i32;

macro_rules! id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(pub u64);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id!(
    PlayerId,
    "A player, as the session identifies it for the lifetime of the connection."
);
id!(
    EntityId,
    "An entity of a map (ship, alien, P.E.T., box, ore, station)."
);
id!(
    SaveId,
    "A save slot (one `profile.json` per slot in OpenOrbit)."
);
