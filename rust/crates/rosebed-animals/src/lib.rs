//! Rust port of rosebed's passive animal mobs.
//!
//! This crate ports `src/game/entity/{Chicken,Cow,Pig,Sheep}.zig` one Rust
//! module at a time. The animal logic is ported faithfully; everything those
//! modules reach into that has not been ported yet (`Animal`, `Mob`, the
//! `world` types and the generated `assets` module) lives in [`shims`], where
//! each stand-in is marked `PORT-STUB:` and documented.

pub mod chicken;
pub mod cow;
pub mod pig;
pub mod sheep;
pub mod shims;
