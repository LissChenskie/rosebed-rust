//! Rust port of rosebed's world-generation features.
//!
//! Mirrors `src/world/gen/caves.zig`, `lakes.zig`, `springs.zig` and
//! `dungeons.zig` operation for operation, including the RNG draw order.
//! [`shim`] holds the small `World`/`light`/`MobSpawner` surface the modules
//! touch: `Chunk`, `Chest`, items and the fluid simulation come from their real
//! workspace ports, while the `World`, `light` and `MobSpawner` shims remain
//! because this crate sits below `rosebed-terrain`, which makes depending on
//! `rosebed-world`/`rosebed-light`/`rosebed-mobs` a cycle.

pub mod caves;
pub mod dungeons;
pub mod lakes;
pub mod shim;
pub mod springs;
