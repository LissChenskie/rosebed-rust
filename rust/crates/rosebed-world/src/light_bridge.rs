//! Adapter onto the real `rosebed-light` engine.
//!
//! `rosebed-light` is the real port of `light.zig`, and its engine is generic
//! over [`LightWorld`]. This crate implements that trait for [`World`], so the
//! engine relights this world in place: no chunk neighbourhood is copied and
//! no lighting logic is duplicated here.
//!
//! The free functions keep the entry points the rest of the workspace already
//! calls; they forward straight to the engine.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::Chunk;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_light::light as engine;
use rosebed_light::light::LightWorld;

use crate::world::World;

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
        self.brightness[level as usize]
    }
}

pub fn default_brightness_table() -> [f32; 16] {
    engine::BRIGHTNESS_TABLE
}

pub fn generate_skylight_map(chunk: &mut Chunk) {
    engine::generate_skylight_map(chunk);
}

pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    engine::relight_chunk(world, chunk_x, chunk_z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relighting_runs_on_the_real_world_in_place() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set_block(x, 0, z, Block::stone);
                }
            }
            chunk.set_block(8, 1, 8, Block::glowstone);
        }

        relight_chunk(&mut world, 0, 0);

        assert_eq!(15, world.get_block_light(BlockPos::new(8, 1, 8)));
        assert_eq!(14, world.get_block_light(BlockPos::new(9, 1, 8)));
        assert_eq!(13, world.get_block_light(BlockPos::new(10, 1, 8)));
        assert_eq!(15, world.get_sky_light(BlockPos::new(8, 5, 8)));
        assert_eq!(0, world.get_sky_light(BlockPos::new(8, 0, 8)));
    }

    #[test]
    fn relighting_borrows_light_across_a_chunk_seam() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set_block(x, 0, z, Block::stone);
                }
            }
        }
        {
            let chunk = world.create_chunk(1, 0);
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set_block(x, 0, z, Block::stone);
                    chunk.set_block(x, 3, z, Block::stone);
                }
            }
        }

        relight_chunk(&mut world, 0, 0);
        relight_chunk(&mut world, 1, 0);

        assert_eq!(15, world.get_sky_light(BlockPos::new(15, 2, 8)));
        assert_eq!(14, world.get_sky_light(BlockPos::new(16, 2, 8)));
        assert_eq!(13, world.get_sky_light(BlockPos::new(17, 2, 8)));
    }
}
