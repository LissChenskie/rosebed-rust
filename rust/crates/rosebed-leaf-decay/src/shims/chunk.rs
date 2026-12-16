//! PORT-STUB: minimal local stand-in for `src/world/Chunk.zig`.
//!
//! The block array layout (index `(x << 11) | (z << 7) | y`) matches the
//! original. Metadata and light are kept as one byte per cell instead of
//! packed nibbles; every stored value is still a 4-bit level, so get/set
//! behavior is identical. Climate, height map, tile entities and the modified
//! flag are not shimmed.

use crate::shims::block::Block;

pub const WIDTH: i32 = 16;
pub const HEIGHT: i32 = 128;
pub const VOLUME: usize = (WIDTH * HEIGHT * WIDTH) as usize;

fn block_index(x: u32, y: u32, z: u32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<Block>,
    pub metadata: Vec<u8>,
    pub sky_light: Vec<u8>,
    pub block_light: Vec<u8>,
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; VOLUME],
            metadata: vec![0; VOLUME],
            sky_light: vec![0; VOLUME],
            block_light: vec![0; VOLUME],
        }
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[block_index(x, y, z)] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata[block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata[block_index(x, y, z)] = value & 0xF;
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light[block_index(x, y, z)]
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light[block_index(x, y, z)]
    }
}
