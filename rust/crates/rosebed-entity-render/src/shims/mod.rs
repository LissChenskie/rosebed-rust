//! The modules `entity_render.zig` imports, kept as the crate's private view
//! of the workspace ports. `held_item` is a pure re-export of the real
//! `rosebed-held-item` helpers, `chunk_mesher` forwards to the real
//! `rosebed-chunk-mesher`, and `world` re-exports the real world crates and
//! light engine. Only `game`'s Copy render snapshots and `world`'s
//! `ChunkView` / testing helper remain local adapters, each marked
//! `PORT-STUB` with the exact reason it could not be replaced.

#![allow(dead_code)]
pub mod chunk_mesher;
pub mod game;
pub mod held_item;
pub mod world;
