//! PORT-STUB: the subset of `src/world/World.zig` that `chunk_mesher.zig`
//! touches: chunk storage, block/light accessors and the fields the view and
//! the light code read. The chunk-lookup cache, ticking, entities, sounds and
//! persistence are not reproduced.

use std::collections::HashMap;

use rosebed_core::world::block_pos::BlockPos;

use super::block::Block;
use super::chunk::{Chunk, HEIGHT, WIDTH};
use super::light;
use super::{BlockSource, LightSource, div_floor, floor_mod};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

pub struct World {
    pub chunks: HashMap<ChunkCoord, Box<Chunk>>,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
    pub editing_blocks: bool,
}

impl Default for World {
    fn default() -> World {
        World::init()
    }
}

impl World {
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            skylight_subtracted: 0,
            brightness: light::BRIGHTNESS_TABLE,
            editing_blocks: false,
        }
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks
            .get(&ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .map(|c| &**c)
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks
            .get_mut(&ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .map(|c| &mut **c)
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        let coord = ChunkCoord {
            x: chunk_x,
            z: chunk_z,
        };
        &mut **self
            .chunks
            .entry(coord)
            .or_insert_with(|| Box::new(Chunk::new(chunk_x, chunk_z)))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    /// `setBlockWithNotify`, minus the redstone/leaf/light notifications the
    /// shim does not reproduce: the mesher tests relight explicitly anyway.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            0,
        );
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.get_chunk(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_light(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            div_floor(pos.x, WIDTH as i32),
            div_floor(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }
}

impl BlockSource for World {
    fn get_block(&self, pos: BlockPos) -> Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

impl LightSource for World {
    fn get_sky_light(&self, pos: BlockPos) -> u8 {
        World::get_sky_light(self, pos)
    }

    fn get_block_light(&self, pos: BlockPos) -> u8 {
        World::get_block_light(self, pos)
    }

    fn skylight_subtracted(&self) -> u8 {
        self.skylight_subtracted
    }

    fn brightness(&self) -> &[f32; 16] {
        &self.brightness
    }
}
