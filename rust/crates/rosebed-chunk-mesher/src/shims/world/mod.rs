//! PORT-STUB: the subset of `src/world/root.zig` that `chunk_mesher.zig`
//! touches. Every module below reproduces only the pieces the mesher calls,
//! extracted from the real Zig sources; see each file's header.
//!
//! The Zig code passes `*const World` and `*const ChunkView` to functions
//! declared with `anytype`; the port uses the [`BlockSource`] / [`LightSource`]
//! traits for the same polymorphism.

pub mod block;
pub mod chunk;
pub mod chunk_view;
pub mod fluid;
pub mod light;
pub mod portal;
pub mod redstone;
pub mod testing;
pub mod world;

pub use block::{Block, FaceTextures, Material, Shape, Side, TileTurn};
pub use chunk::Chunk;
pub use chunk_view::{CellLight, ChunkView, LightCache};
pub use rosebed_core::world::block_pos::BlockPos;
pub use world::World;

/// `block.Bounds`: an axis-aligned box in block-local space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// The `anytype` world-map surface used by `block`, `fluid` and `redstone`.
pub trait BlockSource {
    fn get_block(&self, pos: BlockPos) -> Block;
    fn get_block_metadata(&self, pos: BlockPos) -> u8;
}

/// The `anytype` world-map surface used by `light`.
pub trait LightSource: BlockSource {
    fn get_sky_light(&self, pos: BlockPos) -> u8;
    fn get_block_light(&self, pos: BlockPos) -> u8;
    fn skylight_subtracted(&self) -> u8;
    fn brightness(&self) -> &[f32; 16];
}

/// `@divFloor(a, b)` for a positive divisor.
pub(crate) fn div_floor(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}

/// `@mod(a, b)` for a positive divisor.
pub(crate) fn floor_mod(a: i32, b: i32) -> i32 {
    a.rem_euclid(b)
}
