//! Local stand-ins for the rosebed modules the animal ports need but that are
//! not ported to Rust yet.
//!
//! Every submodule covers exactly the surface `Chicken`, `Cow`, `Pig` and
//! `Sheep` use, extracted from the real Zig sources, and is marked
//! `PORT-STUB:` with what was kept and what was left out.

/// The Rust stand-in for Zig's `anyerror`.
pub type Error = Box<dyn std::error::Error>;

pub mod animal;
pub mod assets;
pub mod mob;
pub mod world;
