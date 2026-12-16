//! Local stand-ins for dependencies that have not been ported yet.
//!
//! Other agents are porting `rosebed-world`, `rosebed-entity`,
//! `rosebed-game-physics` and friends in parallel, so this crate only depends
//! on `rosebed-core`. Each submodule mirrors the public surface of one Zig
//! module closely enough for the ported entity effects to compile and their
//! tests to run, and only covers what those modules actually use.

pub mod assets;
pub mod entity;
pub mod inventory;
pub mod item;
pub mod item_entity;
pub mod physics;
pub mod player;
pub mod world;
