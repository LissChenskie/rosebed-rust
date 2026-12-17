//! Rust port of rosebed's terrain generation entry points.
//!
//! Mirrors `src/world/gen/TerrainGenerator.zig` and
//! `src/world/gen/generator.zig` operation for operation. Generation runs on
//! the real workspace ports (`rosebed-block`, `rosebed-chunk`,
//! `rosebed-worldgen`); the feature, decoration and nether passes are adapted
//! onto their real crates in [`shim`]. What remains local is forced by the
//! dependency graph: the `World` container (this crate sits below
//! `rosebed-world`, `rosebed-light` and `rosebed-save`) and the `Chunk::new`
//! constructor adapter (kept for the crates above that call it). Each is
//! marked `PORT-STUB` with the exact reason.

pub mod generator;
pub mod shim;
pub mod terrain_generator;
