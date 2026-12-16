//! PORT-STUB: minimal local stand-in for `src/world/World.zig`.
//!
//! Covers the storage, metadata and random-tick seam that `leaf_decay.zig`
//! (and its carried-over tests) reach. Chunk storage is a plain map of owned
//! chunks; `setBlockWithNotify` keeps only the `leaf_decay` half of the
//! notification chain. Fluid, redstone, TNT, weather, tile entities, sound
//! and render access are not shimmed.

use std::collections::HashMap;

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::leaf_decay;
use crate::shims::block::{Block, Stack};
use crate::shims::chunk::{Chunk, HEIGHT, WIDTH};

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

pub const RANDOM_TICK_SAMPLES: usize = 80;
const RANDOM_TICK_CHUNK_RADIUS: i32 = 9;
pub const LIGHTNING_ODDS: i32 = 100000;
pub const SNOW_ODDS: i32 = 16;
pub const CAVE_SOUND_LIGHT_ROLL: i32 = 8;

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub dropped: Vec<DroppedBlock>,
    pub rand: JavaRandom,
    pub update_lcg: i32,
    pub sound_counter: i32,
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
            dropped: Vec::new(),
            rand: JavaRandom::new(0),
            update_lcg: 0,
            sound_counter: 0,
        }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT {
            return Block::Air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)) else {
            return Block::Air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)))
        else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)))
        else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
            value,
        );
    }

    pub fn chunks_exist(&self, min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> bool {
        if max_y < 0 || min_y >= HEIGHT {
            return false;
        }
        let mut chunk_x = floor_div(min_x, WIDTH);
        while chunk_x <= floor_div(max_x, WIDTH) {
            let mut chunk_z = floor_div(min_z, WIDTH);
            while chunk_z <= floor_div(max_z, WIDTH) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)))
        else {
            return;
        };
        let local_x = floor_mod(pos.x, WIDTH) as u32;
        let local_y = pos.y as u32;
        let local_z = floor_mod(pos.z, WIDTH) as u32;
        let previous = chunk.get_block(local_x, local_y, local_z);
        let _previous_meta = chunk.get_block_metadata(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        // PORT-STUB: redstone.onBlockRemoved is not shimmed.
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        if previous != id {
            leaf_decay::on_block_removed(self, pos, previous);
        }
        // PORT-STUB: onBlockAdded and notifyBlockChange are not shimmed.
    }

    pub fn tick_random_blocks(&mut self, center_chunk_x: i32, center_chunk_z: i32) {
        if self.sound_counter > 0 {
            self.sound_counter -= 1;
        }

        for chunk_x in center_chunk_x - RANDOM_TICK_CHUNK_RADIUS..=center_chunk_x + RANDOM_TICK_CHUNK_RADIUS {
            for chunk_z in
                center_chunk_z - RANDOM_TICK_CHUNK_RADIUS..=center_chunk_z + RANDOM_TICK_CHUNK_RADIUS
            {
                if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
                    continue;
                }
                let base_x = chunk_x * WIDTH;
                let base_z = chunk_z * WIDTH;

                if self.sound_counter == 0 {
                    self.play_cave_ambience(chunk_x, chunk_z);
                }

                // The rolls are still drawn so the RNG stream stays aligned
                // with the original even though nothing can happen yet.
                let _ = self.rand.next_int_bound(LIGHTNING_ODDS);
                // PORT-STUB: weather is not shimmed, so no lightning strike lands.

                if self.rand.next_int_bound(SNOW_ODDS) == 0 {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    // PORT-STUB: settleFrost needs biomes and weather.
                }

                // PORT-STUB: the prefetch pass reads a local copy of
                // update_lcg and never writes it back, so it is skipped.

                for _ in 0..RANDOM_TICK_SAMPLES {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let local_x = (bits & 15) as u32;
                    let local_z = ((bits >> 8) & 15) as u32;
                    let local_y = ((bits >> 16) & 127) as u32;
                    let sampled = self.chunks[&(chunk_x, chunk_z)].get_block(local_x, local_y, local_z);
                    let at = BlockPos::new(
                        base_x + local_x as i32,
                        local_y as i32,
                        base_z + local_z as i32,
                    );

                    if sampled == Block::Leaves {
                        leaf_decay::tick(self, at);
                        continue;
                    }
                    // PORT-STUB: the random-tick hooks of the other blocks are
                    // not shimmed; `leaf_decay` is the only one this crate ports.
                }
            }
        }
    }

    /// PORT-STUB: the draw sequence of `playCaveAmbience` is kept up to the
    /// missing listener probe. Without an entity probe no cave sound is ever
    /// played (and the pitch/interval draws after it never happen).
    fn play_cave_ambience(&mut self, chunk_x: i32, chunk_z: i32) {
        self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
        let bits = self.update_lcg >> 2;
        let local_x = (bits & 15) as u32;
        let local_z = ((bits >> 8) & 15) as u32;
        let local_y = ((bits >> 16) & 127) as u32;

        let (sampled, sky_light, block_light) = {
            let chunk = &self.chunks[&(chunk_x, chunk_z)];
            (
                chunk.get_block(local_x, local_y, local_z),
                chunk.get_sky_light(local_x, local_y, local_z),
                chunk.get_block_light(local_x, local_y, local_z),
            )
        };
        if sampled != Block::Air {
            return;
        }
        let full_light = sky_light.max(block_light);
        if full_light as i32 > self.rand.next_int_bound(CAVE_SOUND_LIGHT_ROLL) {
            return;
        }
        if sky_light > 0 {
            return;
        }
        // PORT-STUB: no entity probe exists, so there is no listener to play for.
    }
}
