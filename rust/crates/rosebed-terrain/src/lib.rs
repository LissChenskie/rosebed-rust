//! Rust port of rosebed's terrain generation entry points.
//!
//! Mirrors `src/world/gen/TerrainGenerator.zig` and
//! `src/world/gen/generator.zig` operation for operation. The dependencies that
//! are still being ported in parallel (`Chunk`, `World`, the carvers and
//! decorators, `NetherGenerator`) are covered by the minimal local shims in
//! [`shim`], each extracted from the matching Zig source and marked
//! `PORT-STUB`.

pub mod generator;
pub mod shim;
pub mod terrain_generator;
