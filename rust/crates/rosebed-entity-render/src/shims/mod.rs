//! Local stand-ins for the modules `entity_render.zig` imports that are not
//! ported into this crate yet. Each file is marked `PORT-STUB` and mirrors the
//! real Zig declarations' signatures, not their full behavior.

#![allow(dead_code)]
pub mod atlas;
pub mod chunk_mesher;
pub mod colorizer;
pub mod game;
pub mod held_item;
pub mod mob_model;
pub mod world;
