//! Minimal local shims for the `Block` and `Chunk` APIs the ported modules use.
//!
//! The full ports live elsewhere (or are being ported in parallel), so this
//! module extracts only the pieces `biome.zig` and `density.zig` touch from
//! `src/world/block.zig` and `src/world/Chunk.zig`.

// PORT-STUB: minimal `Block` shim, extracted from `src/world/block.zig`.
// Only the variants these modules use are included, keeping their real ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air = 0,
    Grass = 2,
    Dirt = 3,
    Sand = 12,
}

// PORT-STUB: minimal `Chunk` shim, extracted from `src/world/Chunk.zig`.
// Only the block storage and accessors `density.zig` uses are included.

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [Block; VOLUME],
    pub modified: bool,
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::Air; VOLUME],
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
}
