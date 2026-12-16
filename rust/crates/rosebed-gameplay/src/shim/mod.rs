// PORT-STUB: local stand-ins for the subsystems `explosion.zig` and
// `interact.zig` depend on that have not been ported yet.
//!
//! Each module extracts only the pieces the two ported files use from the
//! corresponding Zig source, keeping the original signatures and behavior for
//! those pieces. Everything here is marked `PORT-STUB`; replace a module with
//! the real ported crate once it lands.

pub mod assets;
pub mod entities;
pub mod entity;
pub mod inventory;
pub mod level;
pub mod mobs;
pub mod player;
pub mod raycast;
pub mod stats;
pub mod world;
