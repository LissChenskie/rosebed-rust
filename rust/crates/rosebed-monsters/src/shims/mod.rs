//! Local adapters for the pieces of the game the four monster files reach.
//!
//! Modules whose real port is usable from this crate are thin adapters over
//! it (`assets` over the generated `rosebed-assets` registry, `entity`,
//! `item`, `light`, `pathfinder`, `physics`, `player`, `raycast`, `testing`
//! over `rosebed-chunk-view`, `world`).
//! The rest are minimal local stand-ins for modules that either have no real
//! port yet or whose port is tied to its own private shim stack; each is
//! marked `PORT-STUB:` with the exact reason.

pub mod animal;
pub mod assets;
pub mod entities;
pub mod entity;
pub mod explosion;
pub mod item;
pub mod light;
pub mod mob;
pub mod monster;
pub mod pathfinder;
pub mod physics;
pub mod player;
pub mod raycast;
pub mod testing;
pub mod world;
