//! Rust port of rosebed's fluid simulation.
//!
//! [`fluid`] mirrors `src/world/fluid.zig` operation for operation on top of
//! the real `rosebed-block` and `rosebed-chunk` crates. The world it mutates is
//! abstracted by [`fluid::FluidWorld`], so `rosebed-world` can implement it and
//! call the simulation without a dependency cycle (the same one-way direction
//! as `World.zig` importing `fluid.zig`). [`test_world`] is a local test double
//! implementing the trait for the crate's own tests.

pub mod fluid;

#[cfg(test)]
pub mod test_world;
