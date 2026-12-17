//! Thin adapters for the rosebed modules the animal ports still need.
//!
//! `assets` is a thin adapter over the generated `rosebed-assets` registry
//! (`Sound` itself is `rosebed-world`'s key-only adapter type), and `animal`
//! and `world` are real workspace ports; the remaining pieces are marked
//! `PORT-STUB:` with the exact reason they cannot be replaced yet.

/// The Rust stand-in for Zig's `anyerror`.
pub type Error = Box<dyn std::error::Error>;

pub mod assets;
pub mod mob;
pub mod world;
