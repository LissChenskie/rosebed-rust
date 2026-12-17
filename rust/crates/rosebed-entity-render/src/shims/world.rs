//! Thin re-exports of the real workspace world crates.
//!
//! `World`, `Chunk`, `Block`, `Side`, the item id space and the light engine
//! come from `rosebed-world`, `rosebed-chunk`, `rosebed-block`,
//! `rosebed-item` and `rosebed-light`. The light accessors are the engine's
//! own functions: `rosebed-light` is generic over `LightWorld` and
//! `rosebed-world` implements that trait for the real `World`, so no sampling
//! logic is duplicated here.
//!
//! `ChunkView` and `testing::flat_world` come from `rosebed-chunk-view`, the
//! real port of `ChunkView.zig` / `testing.zig`. That view is built on the real
//! `rosebed-world` / `rosebed-chunk` / `rosebed-block` types, so the entity
//! renderer re-exports it instead of keeping a local adapter.

#![allow(dead_code)]

pub use rosebed_block::block;
pub use rosebed_block::block::{Block, Side};
pub use rosebed_chunk::chunk::Chunk;
pub use rosebed_chunk_view::chunk_view::ChunkView;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_item::item;
pub use rosebed_world::tile_shims::piston;
pub use rosebed_world::world::World;

pub const CHUNK_WIDTH: usize = rosebed_chunk::chunk::WIDTH;
pub const CHUNK_HEIGHT: usize = rosebed_chunk::chunk::HEIGHT;

// ---------------------------------------------------------------------------
// light
// ---------------------------------------------------------------------------

pub mod light {
    pub use rosebed_light::light::{
        brightness_at, brightness_table, emission, level_at, relight_chunk, BRIGHTNESS_TABLE,
        MAX_LEVEL,
    };
}

// ---------------------------------------------------------------------------
// testing
// ---------------------------------------------------------------------------

pub mod testing {
    pub use rosebed_chunk_view::testing::flat_world;
}
