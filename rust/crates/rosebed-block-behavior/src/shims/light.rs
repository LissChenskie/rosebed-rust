//! Adapter onto the real `rosebed-light` engine.
//!
//! `rosebed-light` is the workspace port of `src/world/light.zig` and is
//! generic over [`LightWorld`]. Implementing that trait for this crate's
//! [`World`] keeps a single copy of the lighting algorithm: `opacity`,
//! `emission`, `levelAt` (including light borrowed by slabs and stairs) and
//! `relightChunk` all come from the engine.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::Chunk;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_light::light::{LightWorld, BRIGHTNESS_TABLE};

pub use rosebed_light::light::{emission, level_at, opacity, relight_chunk};

use crate::shims::world::World;

impl LightWorld for World {
    fn get_block(&self, pos: BlockPos) -> Block {
        World::get_block(self, pos)
    }

    fn get_sky_light(&self, pos: BlockPos) -> u8 {
        World::get_sky_light(self, pos)
    }

    fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        World::set_sky_light(self, pos, value);
    }

    fn get_block_light(&self, pos: BlockPos) -> u8 {
        World::get_block_light(self, pos)
    }

    fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        World::set_block_light(self, pos, value);
    }

    fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        World::get_chunk(self, chunk_x, chunk_z)
    }

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        World::get_chunk_mut(self, chunk_x, chunk_z)
    }

    fn skylight_subtracted(&self) -> u8 {
        self.skylight_subtracted
    }

    fn brightness(&self, level: u8) -> f32 {
        BRIGHTNESS_TABLE[(level as usize).min(BRIGHTNESS_TABLE.len() - 1)]
    }
}
