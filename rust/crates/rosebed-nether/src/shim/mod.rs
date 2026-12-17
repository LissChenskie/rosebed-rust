//! Local shims for the dependencies the ported modules use.
//!
//! `block`, `chunk` and `climate` now re-export the real workspace ports, and
//! `density` re-exports the upstream math while keeping its own `fill` for the
//! reasons documented there. The remaining modules (`caves`, `decorate`,
//! `light`, `springs`, `world`) are still local because their real ports are
//! bound to other crates' local shim types, or cannot be depended on from here
//! at all (`rosebed-light`/`rosebed-world` reach this crate through
//! `rosebed-terrain`). Each file documents its own reason.

pub mod block;
pub mod caves;
pub mod chunk;
pub mod climate;
pub mod decorate;
pub mod density;
pub mod light;
pub mod springs;
pub mod world;
