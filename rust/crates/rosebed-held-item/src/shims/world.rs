//! PORT-STUB: stands in for `src/world/World.zig` and `src/world/ChunkView.zig`.
//!
//! The real world is a 16x16x128 chunk store with lighting, tile entities and
//! ticking. The ported render code only asks it for a chunk lookup, the
//! climate at a column, and light levels, so the shim keeps a map of chunks
//! holding the default climate arrays. A created chunk has no block data and
//! is treated as empty and fully sky-lit, which is what a fresh chunk looks
//! like before generation writes anything into it.

use std::collections::HashMap;

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::Block;
use crate::shims::light;

pub const CHUNK_WIDTH: i32 = 16;
pub const CHUNK_HEIGHT: i32 = 128;
const CHUNK_CELLS: usize = 16 * 16;

#[derive(Clone)]
pub struct Chunk {
    temperature: [f32; CHUNK_CELLS],
    humidity: [f32; CHUNK_CELLS],
}

impl Default for Chunk {
    fn default() -> Self {
        Chunk {
            temperature: [0.5; CHUNK_CELLS],
            humidity: [0.5; CHUNK_CELLS],
        }
    }
}

impl Chunk {
    fn height_map_index(x: u32, z: u32) -> usize {
        ((z << 4) | x) as usize
    }

    pub fn get_temperature(&self, x: u32, z: u32) -> f32 {
        self.temperature[Self::height_map_index(x, z)]
    }

    pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
        self.humidity[Self::height_map_index(x, z)]
    }
}

pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
}

impl World {
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            skylight_subtracted: 0,
            brightness: light::brightness_table(0.05),
        }
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks.entry((chunk_x, chunk_z)).or_default()
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        sky_light(
            self.get_chunk(pos.x.div_euclid(CHUNK_WIDTH), pos.z.div_euclid(CHUNK_WIDTH)),
            pos,
        )
    }

    pub fn get_block_light(&self, _pos: BlockPos) -> u8 {
        0
    }
}

fn sky_light(chunk: Option<&Chunk>, pos: BlockPos) -> u8 {
    if pos.y < 0 {
        return 0;
    }
    if pos.y >= CHUNK_HEIGHT {
        return 15;
    }
    if chunk.is_none() {
        return 0;
    }
    // An empty chunk is open to the sky.
    15
}

/// A view over a 3x3 chunk neighbourhood. The real one caches the nine chunk
/// pointers for lighting; the shim delegates every lookup to the world, which
/// answers identically.
pub struct ChunkView<'a> {
    world: &'a World,
    pub brightness: [f32; 16],
    pub skylight_subtracted: u8,
}

impl<'a> ChunkView<'a> {
    pub const SPAN: i32 = 3;

    pub fn at(world: &'a World, _x: i32, _z: i32) -> ChunkView<'a> {
        ChunkView {
            world,
            brightness: world.brightness,
            skylight_subtracted: world.skylight_subtracted,
        }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&'a Chunk> {
        self.world.get_chunk(chunk_x, chunk_z)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return Block::Air;
        }
        if self
            .get_chunk(pos.x.div_euclid(CHUNK_WIDTH), pos.z.div_euclid(CHUNK_WIDTH))
            .is_none()
        {
            return Block::Air;
        }
        Block::Air
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        sky_light(
            self.get_chunk(pos.x.div_euclid(CHUNK_WIDTH), pos.z.div_euclid(CHUNK_WIDTH)),
            pos,
        )
    }

    pub fn get_block_light(&self, _pos: BlockPos) -> u8 {
        0
    }
}
