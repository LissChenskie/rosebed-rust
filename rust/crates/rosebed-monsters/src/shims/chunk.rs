//! PORT-STUB: minimal stand-in for `src/world/Chunk.zig`.

use crate::shims::block::Block;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
    metadata: Vec<u8>,
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    height_map: [u8; WIDTH * WIDTH],
    temperature: [f32; WIDTH * WIDTH],
    humidity: [f32; WIDTH * WIDTH],
    pub modified: bool,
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
            height_map: [0; WIDTH * WIDTH],
            temperature: [0.5; WIDTH * WIDTH],
            humidity: [0.5; WIDTH * WIDTH],
            modified: false,
        }
    }

    fn block_index(x: usize, y: usize, z: usize) -> usize {
        (x << 11) | (z << 7) | y
    }

    fn pair_index(x: usize, z: usize) -> usize {
        (z << 4) | x
    }

    pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
        self.modified = true;
    }

    pub fn get_block_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
        self.metadata[Self::block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.metadata[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.sky_light[Self::block_index(x, y, z)]
    }

    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.sky_light[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.block_light[Self::block_index(x, y, z)]
    }

    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.block_light[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_height_value(&self, x: usize, z: usize) -> u8 {
        self.height_map[Self::pair_index(x, z)]
    }

    pub fn set_height_value(&mut self, x: usize, z: usize, value: u8) {
        self.height_map[Self::pair_index(x, z)] = value;
        self.modified = true;
    }

    pub fn get_temperature(&self, x: usize, z: usize) -> f32 {
        self.temperature[Self::pair_index(x, z)]
    }

    pub fn get_humidity(&self, x: usize, z: usize) -> f32 {
        self.humidity[Self::pair_index(x, z)]
    }

    pub fn set_climate(&mut self, x: usize, z: usize, temperature: f32, humidity: f32) {
        self.temperature[Self::pair_index(x, z)] = temperature;
        self.humidity[Self::pair_index(x, z)] = humidity;
    }
}
