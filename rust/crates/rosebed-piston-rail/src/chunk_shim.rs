// PORT-STUB: Minimal extraction of `src/world/Chunk.zig` (with `NibbleArray`
// folded in as a masked byte array) covering exactly the block/metadata
// storage the local `World` shim needs. Lighting, height maps, climate,
// entities and save bookkeeping are omitted; the full port lives elsewhere.

use crate::block_shim::Block;

/// From `Chunk.width`.
pub const WIDTH: i32 = 16;
/// From `Chunk.height`.
pub const HEIGHT: i32 = 128;
/// From `Chunk.volume`.
pub const VOLUME: usize = (WIDTH * HEIGHT * WIDTH) as usize;

/// From `Chunk`.
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
    /// From `Chunk.metadata` (`NibbleArray` stores 4-bit values).
    metadata: Vec<u8>,
    pub modified: bool,
}

impl Chunk {
    /// From `Chunk.init`.
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; VOLUME],
            metadata: vec![0; VOLUME],
            modified: false,
        }
    }

    /// From `Chunk.blockIndex`.
    fn block_index(x: usize, y: usize, z: usize) -> usize {
        (x << 11) | (z << 7) | y
    }

    /// From `Chunk.getBlock`.
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
        self.blocks[Chunk::block_index(x, y, z)]
    }

    /// From `Chunk.setBlock`.
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: Block) {
        self.blocks[Chunk::block_index(x, y, z)] = id;
        self.modified = true;
    }

    /// From `Chunk.getBlockMetadata`.
    pub fn get_block_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
        self.metadata[Chunk::block_index(x, y, z)] & 0xF
    }

    /// From `Chunk.setBlockMetadata` (the value is a `u4` in the original).
    pub fn set_block_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.metadata[Chunk::block_index(x, y, z)] = value & 0xF;
        self.modified = true;
    }
}
