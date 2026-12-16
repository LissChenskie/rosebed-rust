//! PORT-STUB: minimal local stand-in for `src/world/Chunk.zig`.
//!
//! The block array layout (index `(x << 11) | (z << 7) | y`) and the height
//! map layout match the original. The nibble arrays are kept as one byte per
//! cell instead of packed nibbles; every stored value is still a 4-bit level,
//! so get/set behavior is identical. Climate, tile entities and the modified
//! flag are not shimmed.

use crate::shims::block::Block;

pub const WIDTH: i32 = 16;
pub const HEIGHT: i32 = 128;
pub const VOLUME: usize = (WIDTH * HEIGHT * WIDTH) as usize;

const WIDTH_U: usize = WIDTH as usize;
const HEIGHT_U: usize = HEIGHT as usize;

fn block_index(x: u32, y: u32, z: u32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}

fn height_map_index(x: u32, z: u32) -> usize {
    ((z << 4) | x) as usize
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<Block>,
    pub metadata: Vec<u8>,
    pub sky_light: Vec<u8>,
    pub block_light: Vec<u8>,
    pub height_map: [u8; WIDTH_U * WIDTH_U],
}

impl Chunk {
    pub const WIDTH: i32 = crate::shims::chunk::WIDTH;
    pub const HEIGHT: i32 = crate::shims::chunk::HEIGHT;

    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; VOLUME],
            metadata: vec![0; VOLUME],
            sky_light: vec![0; VOLUME],
            block_light: vec![0; VOLUME],
            height_map: [0; WIDTH_U * WIDTH_U],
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

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[height_map_index(x, z)]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[height_map_index(x, z)] = value;
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light[block_index(x, y, z)]
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light[block_index(x, y, z)] = value & 0xF;
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light[block_index(x, y, z)]
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light[block_index(x, y, z)] = value & 0xF;
    }

    /// PORT-STUB: only the height map, which `canBlockSeeTheSky` reads.
    pub fn height(&self) -> usize {
        HEIGHT_U
    }
}
