//! The modules `entity_render.zig` imports that this crate cannot take
//! directly from a workspace crate. `world` and `held_item` are thin adapters
//! onto real ports; `chunk_mesher` and `game` stay local shims. Each file is
//! marked `PORT-STUB` with the exact reason it could not be replaced.

#![allow(dead_code)]
pub mod chunk_mesher;
pub mod game;
pub mod held_item;
pub mod world;
