//! Rust port of rosebed's fluid simulation.
//!
//! [`fluid`] mirrors `src/world/fluid.zig` operation for operation on top of
//! the real `rosebed-block`, `rosebed-chunk` and `rosebed-world` crates.
//! [`world_shim`] is the one remaining local `PORT-STUB`: a thin adapter that
//! wires the fluid callbacks into `rosebed_world::World`, whose own fluid
//! behaviour module is still a no-op.

pub mod fluid;

pub mod world_shim;
