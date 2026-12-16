// PORT-STUB: Minimal extraction of `src/world/Chunk.zig` and
// `src/world/NibbleArray.zig` covering exactly what `fluid.zig` uses: block and
// metadata storage with the original index maths. Light arrays, height map,
// climate, persistence flags and entity storage are omitted; the full port
// lives in the `rosebed-chunk` crate.

use crate::block_shim::Block;

pub const WIDTH: u32 = 16;
pub const HEIGHT: u32 = 128;
pub const VOLUME: usize = (WIDTH * HEIGHT * WIDTH) as usize;

/// From `Chunk.blockIndex`: `(x << 11) | (z << 7) | y`.
fn block_index(x: u32, y: u32, z: u32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}

/// PORT-STUB: port of `src/world/NibbleArray.zig` (4-bit metadata storage).
pub struct NibbleArray {
    data: Box<[u8; VOLUME / 2]>,
}

impl NibbleArray {
    pub fn new() -> NibbleArray {
        NibbleArray {
            data: Box::new([0; VOLUME / 2]),
        }
    }

    /// From `NibbleArray.index`, identical to `Chunk.blockIndex`.
    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0x0F } else { byte >> 4 }
    }

    pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = Self::index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | (value & 0x0F);
        } else {
            self.data[b] = (self.data[b] & 0x0F) | ((value & 0x0F) << 4);
        }
    }
}

/// PORT-STUB: subset of `Chunk`.
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Box<[Block; VOLUME]>,
    metadata: NibbleArray,
    // PORT-STUB: sky_light, block_light, height_map, temperature, humidity,
    // modified and stored_entities from the original are omitted.
}

impl Chunk {
    /// From `Chunk.init`.
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: Box::new([Block::Air; VOLUME]),
            metadata: NibbleArray::new(),
        }
    }

    /// From `Chunk.getBlock`.
    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[block_index(x, y, z)]
    }

    /// From `Chunk.setBlock`.
    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[block_index(x, y, z)] = id;
    }

    /// From `Chunk.getBlockMetadata`.
    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    /// From `Chunk.setBlockMetadata`.
    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata.set(x, y, z, value);
    }
}
