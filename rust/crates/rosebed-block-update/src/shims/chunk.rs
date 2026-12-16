//! PORT-STUB: stands in for `src/world/Chunk.zig` (and the `NibbleArray` it
//! stores metadata in).
//!
//! `block_update.zig` itself only reads `Chunk.height` (in
//! `canPlaceDoorAt`), but the local World shim needs the block/metadata/light
//! storage behind it, so this is a faithful port of the storage half of
//! `Chunk.zig`: same `(x << 11) | (z << 7) | y` indexing, same nibble packing
//! and the same height-map index.

use crate::shims::block::Block;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

#[derive(Clone)]
pub struct NibbleArray {
    data: Box<[u8; VOLUME / 2]>,
}

impl Default for NibbleArray {
    fn default() -> Self {
        NibbleArray {
            data: Box::new([0; VOLUME / 2]),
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
}

#[derive(Clone)]
pub struct Chunk {
    pub blocks: Box<[Block; VOLUME]>,
    pub metadata: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: [u8; WIDTH * WIDTH],
    pub modified: bool,
}

impl Chunk {
    pub fn init() -> Chunk {
        Chunk {
            blocks: Box::new([Block::air; VOLUME]),
            metadata: NibbleArray::default(),
            sky_light: NibbleArray::default(),
            block_light: NibbleArray::default(),
            height_map: [0; WIDTH * WIDTH],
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
}
