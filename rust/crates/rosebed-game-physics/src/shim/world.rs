// PORT-STUB: minimal local stand-in for `src/world/World.zig` and
// `src/world/Chunk.zig`.
//!
//! Only the block accessors, chunk bookkeeping and piston map the ported
//! `physics`/`raycast` modules (and their tests) reach are extracted here. The
//! chunk is a plain flat array instead of the original's fixed `[volume]Block`
//! plus `NibbleArray`s, and the notification paths of
//! `setBlockAndMetadataWithNotify` are not ported.

use std::collections::HashMap;

use rosebed_core::world::block_pos::BlockPos;

use super::block::{Block, Metadata};
use super::piston::Moving;

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
    metadata: Vec<u8>,
}

impl Chunk {
    pub const WIDTH: u32 = 16;
    pub const HEIGHT: u32 = 128;
    pub const VOLUME: usize = (Self::WIDTH as usize) * (Self::HEIGHT as usize) * (Self::WIDTH as usize);

    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; Self::VOLUME],
            metadata: vec![0; Self::VOLUME],
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        let index = Self::block_index(x, y, z);
        self.blocks[index] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> Metadata {
        self.metadata[Self::block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: Metadata) {
        let index = Self::block_index(x, y, z);
        self.metadata[index] = value & 0xF;
    }
}

#[derive(Default)]
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    pub pistons: HashMap<BlockPos, Moving>,
}

impl World {
    pub fn new() -> World {
        World::default()
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return Block::Air;
        }
        let chunk = match self.get_chunk(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return Block::Air,
        };
        chunk.get_block(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> Metadata {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
            value,
        );
    }

    pub fn chunks_exist(
        &self,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> bool {
        if max_y < 0 || min_y >= Chunk::HEIGHT as i32 {
            return false;
        }
        let width = Chunk::WIDTH as i32;
        let mut chunk_x = floor_div(min_x, width);
        while chunk_x <= floor_div(max_x, width) {
            let mut chunk_z = floor_div(min_z, width);
            while chunk_z <= floor_div(max_z, width) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
    }

    /// PORT-STUB: the original notifies redstone, leaf decay and block updates
    /// (`redstone.onBlockRemoved`, `onBlockAdded`, `notifyBlockChange`). Those
    /// subsystems are not ported here; only the block/metadata write is kept.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        let local_x = floor_mod(pos.x, Chunk::WIDTH as i32) as u32;
        let local_z = floor_mod(pos.z, Chunk::WIDTH as i32) as u32;
        chunk.set_block(local_x, pos.y as u32, local_z, id);
        chunk.set_block_metadata(local_x, pos.y as u32, local_z, meta);
    }
}
