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

/// A save slot: the folder name under `save/slots/` in OpenOrbit (`main` by default).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct SaveId(pub String);

impl SaveId {
    /// The `main` slot, OpenOrbit's default.
    pub fn main() -> SaveId {
        SaveId("main".to_string())
    }

    pub fn new(name: impl Into<String>) -> SaveId {
        SaveId(name.into())
    }
}

impl From<&str> for SaveId {
    fn from(name: &str) -> Self {
        SaveId(name.to_string())
    }
}

impl fmt::Display for SaveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
