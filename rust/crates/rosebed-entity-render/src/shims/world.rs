//! Thin adapters onto the real workspace world crates.
//!
//! `World`, `Chunk`, `Block`, `Side`, the item id space and the light engine
//! come from `rosebed-world`, `rosebed-chunk`, `rosebed-block`,
//! `rosebed-item` and `rosebed-light`. The light accessors are the engine's
//! own functions: `rosebed-light` is generic over `LightWorld` and
//! `rosebed-world` implements that trait for the real `World`, so no sampling
//! logic is duplicated here.
//!
//! Only what those crates cannot express for the entity renderer stays here,
//! each with the exact reason:
//!
//! - [`ChunkView`]: PORT-STUB. `rosebed-chunk-view`'s view wraps its own shim
//!   world/chunk and its chunk has no climate accessors, so this view
//!   delegates straight to the real `World` instead.
//! - [`testing::flat_world`]: PORT-STUB, test plumbing only.
//!   `rosebed-chunk-view`'s testing helper builds its own shim world, so this
//!   one builds a real one.

#![allow(dead_code)]

pub use rosebed_block::block;
pub use rosebed_block::block::{Block, Side};
pub use rosebed_chunk::chunk::Chunk;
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
// ChunkView
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct ChunkView<'a> {
    pub world_map: &'a World,
    pub x: i32,
    pub z: i32,
}

impl<'a> ChunkView<'a> {
    pub fn at(world_map: &'a World, x: i32, z: i32) -> ChunkView<'a> {
        ChunkView { world_map, x, z }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&'a Chunk> {
        self.world_map.get_chunk(chunk_x, chunk_z)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        self.world_map.get_block(pos)
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_sky_light(pos)
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_light(pos)
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_metadata(pos)
    }
}

// ---------------------------------------------------------------------------
// testing
// ---------------------------------------------------------------------------

pub mod testing {
    use super::{Block, CHUNK_WIDTH, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                    y += 1;
                }
            }
        }
        world_map
    }
}
