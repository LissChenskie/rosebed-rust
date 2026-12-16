//! PORT-STUB stand-ins for the modules `mob.zig`, `mob_spawner.zig` and
//! `spawner.zig` import that are not ported to Rust yet.
//!
//! Every item here is the smallest local shim covering exactly what the three
//! ported files use, with signatures extracted from the real Zig sources.
//! Items that are not exact ports are marked `// PORT-STUB:`.

pub mod animal;
pub mod entities;
pub mod entity;
pub mod mobs;
pub mod net;
pub mod particle;
pub mod physics;
pub mod player;
pub mod world;

use std::fmt;

/// PORT-STUB: stand-in for `std.mem.Allocator`. Rust allocates through the
/// global allocator, so this carries nothing; it is kept in the signatures so
/// they keep the shape of the Zig originals.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gpa;

pub const GPA: Gpa = Gpa;

/// PORT-STUB: stand-in for Zig's `anyerror`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobError(pub String);

impl MobError {
    pub fn new(message: impl Into<String>) -> MobError {
        MobError(message.into())
    }
}

impl fmt::Display for MobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MobError {}

impl From<&str> for MobError {
    fn from(message: &str) -> MobError {
        MobError(message.to_string())
    }
}

impl From<String> for MobError {
    fn from(message: String) -> MobError {
        MobError(message)
    }
}

pub type MobResult<T> = Result<T, MobError>;
