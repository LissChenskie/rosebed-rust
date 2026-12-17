//! PORT-STUB: adapters onto the real workspace ports for the `src/world/`
//! surface `chunk_mesher.zig` touches.
//!
//! [`block`] is the real `rosebed-block` module, [`World`] the real
//! `rosebed-world` world and [`Chunk`](rosebed_chunk::chunk::Chunk) the real
//! `rosebed-chunk` column. What remains here is only the plumbing that does
//! not line up one-to-one with a real crate API:
//!
//! - [`chunk_view`]: `rosebed-chunk-view` is the real `ChunkView.zig` port but
//!   is built on its own local `Block`/`Chunk`/`World` shims, so it cannot
//!   read the real world the mesher is handed.
//! - [`light`]: the light engine is real (`rosebed-light`); `level_at`,
//!   `brightness_at` and `emission` are its own functions over its
//!   `LightWorld` trait, which [`ChunkView`] implements read-only and
//!   `rosebed-world` implements for [`World`]. Relighting goes through
//!   `rosebed-world`'s `light_bridge`.
//! - [`portal`], [`redstone`]: the real ports take their own local shim world
//!   and block types, not the real `rosebed-world`/`rosebed-block` ones.
//! - [`testing`]: `rosebed-chunk-view`'s `flatWorld` builds its own shim
//!   world, so the two-line helper is repeated over the real world.

pub use rosebed_block::block;
pub mod chunk_view;
pub mod light;
pub mod portal;
pub mod redstone;
pub mod testing;

pub use chunk_view::{CellLight, ChunkView, LightCache};
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_world::world::World;

/// The read-only block surface the Zig code passes as `anytype` to `block`,
/// `fluid` and `redstone`.
pub trait BlockSource {
    fn get_block(&self, pos: BlockPos) -> block::Block;
    fn get_block_metadata(&self, pos: BlockPos) -> u8;
}

impl BlockSource for World {
    fn get_block(&self, pos: BlockPos) -> block::Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

/// `@divFloor(a, b)` for a positive divisor.
pub(crate) fn div_floor(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}

/// `@mod(a, b)` for a positive divisor.
pub(crate) fn floor_mod(a: i32, b: i32) -> i32 {
    a.rem_euclid(b)
}
