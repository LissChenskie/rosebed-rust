//! Test-double world for the ported leaf-decay tests.
//!
//! `leaf_decay.zig` takes a `*World`. The real `World` port lives in
//! `rosebed-world`, but that crate's `leaf_decay` hook is itself still a no-op
//! shim (`rosebed-world`'s `behavior_shims::leaf_decay`), and wiring this crate
//! into it would mean changing `rosebed-world` (the dependency has to point
//! world -> leaf-decay, mirroring `World.zig` importing `leaf_decay.zig`).
//! So the carried-over tests drive this crate's port through this local double.
//!
//! The double mirrors the storage, metadata and random-tick seam of
//! `World.zig` that `leaf_decay.zig` reaches, on top of the real `rosebed-chunk`
//! column and `rosebed-block` registry. Everything else in `World.zig`
//! (weather, frost, the entity listener probe, the redstone/fluid/other block
//! hooks, sounds and rendering) is left out: the tests never reach it, and
//! `rosebed-world` (plus `rosebed-block-behavior` for the random-tick hooks)
//! already owns that behavior.

use std::collections::HashMap;

use rosebed_block::block::{Block, Stack};
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::leaf_decay;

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
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)) else {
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
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)) else {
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
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    pub fn chunks_exist(&self, min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> bool {
        if max_y < 0 || min_y >= HEIGHT as i32 {
            return false;
        }
        let mut chunk_x = floor_div(min_x, WIDTH as i32);
        while chunk_x <= floor_div(max_x, WIDTH as i32) {
            let mut chunk_z = floor_div(min_z, WIDTH as i32);
            while chunk_z <= floor_div(max_z, WIDTH as i32) {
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
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        let local_x = floor_mod(pos.x, WIDTH as i32) as u32;
        let local_y = pos.y as u32;
        let local_z = floor_mod(pos.z, WIDTH as i32) as u32;
        let previous = chunk.get_block(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        if previous != id {
            // PORT-STUB (kept): the double drives only the leaf-decay hook of
            // `World.setBlockAndMetadataWithNotify`. `rosebed-world` owns the
            // rest of the chain (redstone removal, `onBlockAdded`, neighbour
            // notification), but its leaf-decay hook is a no-op, so a test
            // built on it would never reach this crate's port.
            leaf_decay::on_block_removed(self, pos, previous);
        }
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
                let base_x = chunk_x * WIDTH as i32;
                let base_z = chunk_z * WIDTH as i32;

                if self.sound_counter == 0 {
                    self.play_cave_ambience(chunk_x, chunk_z);
                }

                // The roll is kept so the RNG stream matches `World.zig`.
                let _ = self.rand.next_int_bound(LIGHTNING_ODDS);
                // PORT-STUB (kept): the double leaves the weather clear, so no
                // lightning strike can land; only the roll is kept so the RNG
                // stream matches. `rosebed-world` owns the real strike path
                // (over `rosebed-core`'s ported `Weather`).

                if self.rand.next_int_bound(SNOW_ODDS) == 0 {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    // PORT-STUB (kept): `settleFrost` needs biomes
                    // (`rosebed-worldgen`), weather and `block_update`'s
                    // placement checks; the double models none of them and
                    // only mirrors the LCG advance. `rosebed-world` owns the
                    // real frost step.
                }

                // The Zig prefetch pass only warms caches: it walks a local
                // copy of `update_lcg` and never writes it back, so skipping it
                // cannot change any observable state. `core::hint::prefetch_read`
                // is still unstable (`hint_prefetch`) and the arch intrinsics are
                // not portable, so a stable build has nothing to port here.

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

                    if sampled == Block::leaves {
                        leaf_decay::tick(self, at);
                        continue;
                    }
                    // PORT-STUB (kept): only leaf decay is driven here. The
                    // other random-tick hooks are ported in
                    // `rosebed-block-behavior` (`random_tick.rs`) and driven
                    // by `rosebed-world`.
                }
            }
        }
    }

    /// Mirrors the draw sequence of `playCaveAmbience` up to the listener
    /// probe. The double has no entities, so no cave sound is played and the
    /// pitch/interval draws after the probe never happen.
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
        if sampled != Block::air {
            return;
        }
        let full_light = sky_light.max(block_light);
        if full_light as i32 > self.rand.next_int_bound(CAVE_SOUND_LIGHT_ROLL) {
            return;
        }
        if sky_light > 0 {
            return;
        }
        // PORT-STUB (kept): the double has no entity probe, so there is no
        // listener to play for; `rosebed-world` owns the real probe
        // (`EntityProbe`) and the sound it plays.
    }
}
