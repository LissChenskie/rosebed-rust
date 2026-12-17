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
//! - [`light`]: the light engine is real (`rosebed-light`, and
//!   `rosebed-world`'s `light_bridge` for relighting); only the sample
//!   functions stay local because the engine takes its own concrete world.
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

/// The same surface for the light sampling, which also reads the stored
/// light levels and the world's brightness table.
pub trait LightSource: BlockSource {
    fn get_sky_light(&self, pos: BlockPos) -> u8;
    fn get_block_light(&self, pos: BlockPos) -> u8;
    fn skylight_subtracted(&self) -> u8;
    fn brightness(&self) -> &[f32; 16];
}

impl BlockSource for World {
    fn get_block(&self, pos: BlockPos) -> block::Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

impl LightSource for World {
    fn get_sky_light(&self, pos: BlockPos) -> u8 {
        World::get_sky_light(self, pos)
    }

    fn get_block_light(&self, pos: BlockPos) -> u8 {
        World::get_block_light(self, pos)
    }

    fn skylight_subtracted(&self) -> u8 {
        self.skylight_subtracted
    }

    fn brightness(&self) -> &[f32; 16] {
        &self.brightness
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
