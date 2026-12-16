//! PORT-STUB: minimal `World`, extracted from `src/world/World.zig`.
//!
//! The real `World` lives in `rosebed-world`, but it cannot be used here: this
//! crate is below it in the dependency graph (`rosebed-world` -> `rosebed-light`
//! -> `rosebed-terrain`), so depending on it would be a cycle, and its `World`
//! is built on its own chunk/block shims anyway. Only the chunk storage and the
//! block access / generation seam `TerrainGenerator.zig`, `generator.zig` and
//! their tests use are included. Lighting, neighbor notifications, scheduled
//! updates, entities and persistence are not ported.

use std::collections::HashMap;

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use super::GenResult;
use super::chunk::{Chunk, HEIGHT, WIDTH};

/// `generator: anytype` in the original: anything the world can generate
/// through.
pub trait ShapeGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk);
}

#[derive(Default)]
pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
}

impl World {
    pub fn new() -> World {
        World::default()
    }

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn floor_mod(value: i32, divisor: i32) -> i32 {
        value.rem_euclid(divisor)
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_or_generate_chunk<G: ShapeGenerator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> &mut Chunk {
        if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
            // PORT-STUB: World.loadChunk (persistence) is not ported.
            let chunk = self
                .chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::new(chunk_x, chunk_z));
            generator.generate_shape(chunk);
            // PORT-STUB: light.generateSkylightMap is not ported.
        }
        self.chunks.get_mut(&(chunk_x, chunk_z)).unwrap()
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) -> GenResult<()> {
        self.set_block(pos, id);
        // PORT-STUB: the redstone / leaf-decay / fluid / block-update hooks
        // that `setBlockAndMetadataWithNotify` runs are not ported; the block
        // itself is placed immediately, as in the original.
        Ok(())
    }
}
