//! Rust port of rosebed's fluid simulation.
//!
//! [`fluid`] mirrors `src/world/fluid.zig` operation for operation. The
//! `*_shim` modules are local `PORT-STUB` extractions of the not-yet-ported
//! `block.zig`, `Chunk.zig`/`NibbleArray.zig` and `World.zig` pieces that
//! `fluid.zig` depends on; they keep this crate standalone while those ports
//! are done in parallel elsewhere.

pub mod fluid;

pub mod block_shim;
pub mod chunk_shim;
pub mod world_shim;
