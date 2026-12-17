//! PORT-STUB: adapters onto the real workspace ports for the `src/world/`
//! surface `chunk_mesher.zig` touches.
//!
//! [`block`] is the real `rosebed-block` module, [`World`] the real
//! `rosebed-world` world and [`ChunkView`] the real `rosebed-chunk-view` port
//! of `ChunkView.zig` (with its [`LightCache`] and [`CellLight`]). What remains
//! here is only the plumbing that does not line up one-to-one with a real
//! crate API:
//!
//! - [`portal`]: `rosebed-nether::portal` is the real port and its `Block`/
//!   `Side` are real `rosebed-block` re-exports, but its functions take
//!   `rosebed-nether`'s own local `World` shim: the nether crate cannot depend
//!   on `rosebed-world` (world -> light -> terrain -> nether is a cycle). The
//!   four functions the mesher calls are therefore adapted onto the real
//!   world.
//! - [`light`]: the light engine is real (`rosebed-light`); `level_at`,
//!   `brightness_at` and `emission` are its own functions over its
//!   `LightWorld` trait, which [`ChunkView`] and `rosebed-world` implement.
//!   Relighting goes through `rosebed-world`'s `light_bridge`.
//! - [`View`]: carries the `rosebed-fluid` `BlockView` and `rosebed-redstone`
//!   `WorldView` impls for [`ChunkView`]. Both traits are foreign, so Rust's
//!   orphan rule forbids implementing them for the foreign view type; the
//!   local newtype forwards to it.

pub use rosebed_block::block;
pub mod light;
pub mod portal;

pub use rosebed_chunk_view::chunk_view::{CellLight, ChunkView, LightCache};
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

impl BlockSource for ChunkView<'_> {
    fn get_block(&self, pos: BlockPos) -> block::Block {
        ChunkView::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        ChunkView::get_block_metadata(self, pos)
    }
}

/// A borrowed [`BlockSource`] that can carry the foreign-trait impls Rust's
/// orphan rule cannot place on the source type itself.
pub struct View<'a, V: BlockSource + ?Sized>(pub &'a V);

impl<V: BlockSource + ?Sized> rosebed_fluid::fluid::BlockView for View<'_, V> {
    fn get_block(&self, pos: BlockPos) -> block::Block {
        self.0.get_block(pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.0.get_block_metadata(pos)
    }
}

impl<V: BlockSource + ?Sized> rosebed_redstone::redstone::WorldView for View<'_, V> {
    fn get_block(&self, pos: BlockPos) -> block::Block {
        self.0.get_block(pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.0.get_block_metadata(pos)
    }
}
