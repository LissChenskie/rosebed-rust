//! Port of `src/world/Chunk.zig`: one 16x128x16 column of the world.

use rosebed_block::block::Block;
use crate::nibble_array::NibbleArray;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [Block; VOLUME],
    pub metadata: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: [u8; WIDTH * WIDTH],
    pub temperature: [f32; WIDTH * WIDTH],
    pub humidity: [f32; WIDTH * WIDTH],
    pub modified: bool,
    pub stored_entities: bool,
}

impl Chunk {
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::air; VOLUME],
            metadata: NibbleArray::default(),
            sky_light: NibbleArray::default(),
            block_light: NibbleArray::default(),
            height_map: [0; WIDTH * WIDTH],
            temperature: [0.5; WIDTH * WIDTH],
            humidity: [0.5; WIDTH * WIDTH],
            modified: false,
            stored_entities: false,
        }
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[block_index(x, y, z)] = id;
        self.modified = true;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata.set(x, y, z, value);
        self.modified = true;
    }

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[height_map_index(x, z)]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[height_map_index(x, z)] = value;
        self.modified = true;
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light.get(x, y, z)
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light.set(x, y, z, value);
        self.modified = true;
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light.get(x, y, z)
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light.set(x, y, z, value);
        self.modified = true;
    }

    pub fn get_temperature(&self, x: u32, z: u32) -> f32 {
        self.temperature[height_map_index(x, z)]
    }

    pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
        self.humidity[height_map_index(x, z)]
    }

    pub fn set_climate(&mut self, x: u32, z: u32, temperature: f32, humidity: f32) {
        self.temperature[height_map_index(x, z)] = temperature;
        self.humidity[height_map_index(x, z)] = humidity;
    }
}

fn block_index(x: u32, y: u32, z: u32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}

fn height_map_index(x: u32, z: u32) -> usize {
    ((z << 4) | x) as usize
}
