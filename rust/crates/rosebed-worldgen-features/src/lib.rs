//! Rust port of rosebed's world-generation features.
//!
//! Mirrors `src/world/gen/caves.zig`, `lakes.zig`, `springs.zig` and
//! `dungeons.zig` operation for operation, including the RNG draw order.
//! Local shims for the not-yet-ported `Chunk`, `World`, `light`, `chest`,
//! `mob_spawner` and item dependencies live in [`shim`].

pub mod caves;
pub mod dungeons;
pub mod lakes;
pub mod shim;
pub mod springs;
