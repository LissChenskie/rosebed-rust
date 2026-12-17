// PORT-STUB: local stand-ins for the subsystems `explosion.zig` and
// `interact.zig` depend on that cannot be used from this crate yet.
//!
//! Each module extracts only the pieces the two ported files use from the
//! corresponding Zig source, keeping the original signatures and behavior for
//! those pieces. The world primitives are already the real workspace ports
//! (`rosebed-block`, `rosebed-item`, `rosebed-chunk`); the remaining modules
//! are marked `PORT-STUB` because their real crates are typed over other shim
//! families, or sit behind the currently broken `rosebed-terrain` chain, and
//! can be replaced once those are consolidated.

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
