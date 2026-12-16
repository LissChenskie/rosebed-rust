// PORT-STUB: `src/world/World.zig`, `Chunk.zig`, `block.zig` and `testing.zig`,
// cut down to the pieces the entity effects touch: a chunk map, block ids and
// materials, block metadata, and a no-op sound sink.
#![allow(dead_code)]

use std::collections::HashMap;

pub use rosebed_core::world::block_pos::BlockPos;

use rosebed_core::math::Vec3;

use super::assets::Sound;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 128;

/// PORT-STUB: `world.Material` (only the variants these modules inspect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Air,
    Rock,
    Water,
}

impl Material {
    /// Mirrors `Material.blocksGrass` for the variants this shim has.
    pub fn blocks_grass(self) -> bool {
        !matches!(self, Material::Air)
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water)
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }
}

/// PORT-STUB: `world.Block` (only the blocks the ported tests place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Stone,
    StationaryWater,
}

impl Block {
    /// Mirrors `Block.material` for the variants this shim has.
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone => Material::Rock,
            Block::StationaryWater => Material::Water,
        }
    }

    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    /// Mirrors `Block.hasCollision`: every solid block in this shim is a full
    /// cube, and liquids are not solid.
    pub fn has_collision(self) -> bool {
        self.is_solid()
    }
}

/// PORT-STUB: `world.Chunk`.
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [Block; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH],
    pub metadata: [u8; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH],
}

impl Chunk {
    pub const WIDTH: usize = CHUNK_WIDTH;
    pub const HEIGHT: usize = CHUNK_HEIGHT;
    pub const VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::Air; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH],
            metadata: [0; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH],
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
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata[Self::block_index(x, y, z)]
    }
}

/// PORT-STUB: `world.World`.
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
}

impl Default for World {
    fn default() -> World {
        World::init()
    }
}

impl World {
    /// `World.init` takes an allocator in the original; ownership is automatic
    /// in Rust.
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
        }
    }

    /// `World.deinit` - a no-op because the chunks are owned values.
    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    /// PORT-STUB for `World.getChunk`: the original hands out a mutable chunk
    /// pointer through a const world, which Rust spells as `&mut self`.
    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return Block::Air;
        }
        let Some(chunk) = self.chunks.get(&(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        )) else {
            return Block::Air;
        };
        chunk.get_block(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.chunks.get_mut(&(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        )) else {
            return;
        };
        chunk.set_block(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunks.get(&(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        )) else {
            return 0;
        };
        chunk.get_block_metadata(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }

    /// `World.playSoundEffect` forwards to the configured sound sink; the
    /// shim has none, so the sound is dropped exactly as the original does
    /// when no sink is installed.
    pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}
}

/// PORT-STUB: `world.testing`.
pub mod testing {
    use super::{Block, Chunk, World};

    /// `testing.flatWorld`: one chunk of stone filling `y < floor_height`.
    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::init();
        {
            let chunk = w.create_chunk(0, 0);
            for x in 0..Chunk::WIDTH {
                for z in 0..Chunk::WIDTH {
                    let mut y: u32 = 0;
                    while y < floor_height {
                        chunk.set_block(x as u32, y, z as u32, Block::Stone);
                        y += 1;
                    }
                }
            }
        }
        w
    }
}
