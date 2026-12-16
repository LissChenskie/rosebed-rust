//! PORT-STUB: `Chunk`, extracted from `src/world/Chunk.zig`.
//!
//! Only the block storage, climate arrays and accessors `TerrainGenerator.zig`,
//! `generator.zig` and their tests touch are included. Metadata, lighting, the
//! height map and the persistence flags are not ported here.

use rosebed_block::block::Block;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [Block; VOLUME],
    pub temperature: [f32; WIDTH * WIDTH],
    pub humidity: [f32; WIDTH * WIDTH],
    pub modified: bool,
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::air; VOLUME],
            temperature: [0.5; WIDTH * WIDTH],
            humidity: [0.5; WIDTH * WIDTH],
            modified: false,
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
        self.modified = true;
    }

    fn height_map_index(x: u32, z: u32) -> usize {
        ((z << 4) | x) as usize
    }

    pub fn get_temperature(&self, x: u32, z: u32) -> f32 {
        self.temperature[Self::height_map_index(x, z)]
    }

    pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
        self.humidity[Self::height_map_index(x, z)]
    }

    pub fn set_climate(&mut self, x: u32, z: u32, temperature: f32, humidity: f32) {
        self.temperature[Self::height_map_index(x, z)] = temperature;
        self.humidity[Self::height_map_index(x, z)] = humidity;
    }
}
