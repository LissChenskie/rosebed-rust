//! Rust port of rosebed's terrain generation entry points.
//!
//! Mirrors `src/world/gen/TerrainGenerator.zig` and
//! `src/world/gen/generator.zig` operation for operation. Generation runs on
//! the real workspace ports (`rosebed-block`, `rosebed-chunk`,
//! `rosebed-worldgen`); the feature, decoration and nether passes are adapted
//! onto their real crates in [`shim`]. Only the `World` container (this crate
//! sits below `rosebed-world`) and the density `fill` loop (the real one is
//! typed to a reduced block enum) remain local, each marked `PORT-STUB` with
//! the exact reason.

pub mod generator;
pub mod shim;
pub mod terrain_generator;
