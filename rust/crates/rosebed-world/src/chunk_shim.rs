//! PORT-STUB: stands in for `src/world/Chunk.zig` and `src/world/NibbleArray.zig`.
//!
//! These two files are small and self-contained, so the shim is a faithful
//! line-for-line port rather than a stub: same `(x << 11) | (z << 7) | y`
//! indexing, same nibble packing, same height-map index and the same default
//! climate values. Chunk serialization lives in [`crate::save_shim`].

use crate::block_shim::Block;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

// ---------------------------------------------------------------------------
// NibbleArray (`src/world/NibbleArray.zig`)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct NibbleArray {
    data: [u8; VOLUME / 2],
}

impl Default for NibbleArray {
    fn default() -> Self {
        NibbleArray {
            data: [0; VOLUME / 2],
        }
    }
}

impl NibbleArray {
    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0xF } else { byte >> 4 }
    }

    pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = Self::index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | (value & 0xF);
        } else {
            self.data[b] = (self.data[b] & 0x0F) | ((value & 0xF) << 4);
        }
    }

    pub fn raw(&self) -> &[u8; VOLUME / 2] {
        &self.data
    }

    pub fn from_raw(data: [u8; VOLUME / 2]) -> NibbleArray {
        NibbleArray { data }
    }
}

// ---------------------------------------------------------------------------
// Chunk (`src/world/Chunk.zig`)
// ---------------------------------------------------------------------------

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
    pub fn new(x: i32, z: i32) -> Chunk {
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

    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk::new(x, z)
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

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata.set(x, y, z, value);
        self.modified = true;
    }

    fn height_map_index(x: u32, z: u32) -> usize {
        ((z << 4) | x) as usize
    }

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[Self::height_map_index(x, z)]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[Self::height_map_index(x, z)] = value;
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
        self.temperature[Self::height_map_index(x, z)]
    }

    pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
        self.humidity[Self::height_map_index(x, z)]
    }

    pub fn set_climate(&mut self, x: u32, z: u32, temperature: f32, humidity: f32) {
        let i = Self::height_map_index(x, z);
        self.temperature[i] = temperature;
        self.humidity[i] = humidity;
    }
}
