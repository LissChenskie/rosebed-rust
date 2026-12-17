//! Adapter over the `rosebed-tiles` port of `src/world/tile.zig`.
//!
//! The shared tile-entity NBT helpers are the real port; nothing is reduced.

pub use rosebed_tiles::tile::{header, is_kind, position};
