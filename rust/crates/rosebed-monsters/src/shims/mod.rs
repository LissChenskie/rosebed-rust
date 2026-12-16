//! Minimal local stand-ins for the not-yet-ported modules that the four
//! monster files import.
//!
//! Each module covers exactly what `creeper.rs`, `skeleton.rs`, `spider.rs`,
//! `zombie.rs` and their carried-over tests reach, extracted from the Zig
//! original. Reductions are marked `PORT-STUB:`.

pub mod animal;
pub mod assets;
pub mod block;
pub mod chunk;
pub mod entities;
pub mod entity;
pub mod entity_nbt;
pub mod explosion;
pub mod item;
pub mod light;
pub mod mob;
pub mod monster;
pub mod net;
pub mod pathfinder;
pub mod physics;
pub mod player;
pub mod raycast;
pub mod testing;
pub mod world;
