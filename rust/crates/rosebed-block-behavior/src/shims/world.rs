//! PORT-STUB: the local `World` surface for `random_tick.rs` and `farming.rs`.
//!
//! `rosebed-world` is the real port of `src/world/World.zig`, but it is built
//! on its own behavior shims and exposes no trait this crate could implement:
//! its random-tick hooks are `rosebed-block`'s no-op callbacks, while this
//! crate is the real port of those callbacks. The storage, notification and
//! random-tick seam the two files (and their tests) reach is therefore kept
//! here. Chunks are the real `rosebed-chunk` columns and blocks are the real
//! `rosebed-block` ids. The notification chain keeps only the `block_update`
//! half of the real one. Fluid, redstone and TNT are not shimmed; tile
//! entities are reduced to signs, and render access is absent.

use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::weather::{FLASH_TICKS, Weather};
use rosebed_worldgen::biome::{self, Biome};

use crate::shims::block::{self, Block, Sound, Stack};
use crate::shims::block_update;
use crate::shims::chunk::Chunk;

const CHUNK_WIDTH: i32 = crate::shims::chunk::WIDTH as i32;
const CHUNK_HEIGHT: i32 = crate::shims::chunk::HEIGHT as i32;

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

/// `sign.Sign`: only the entry's presence matters to `block_update`'s
/// `removeSign`, which this world mirrors.
#[derive(Clone, Debug, Default)]
pub struct Sign;

/// PORT-STUB: the `World.SoundSink` interface, kept as a safe trait object.
/// The real World stores a raw context pointer with function pointers.
pub trait SoundSink {
    fn play_sound(&mut self, sound: Sound, at: Vec3, volume: f32, pitch: f32);
    fn play_record(&mut self, name: Option<&str>, pos: BlockPos);
}

pub const RANDOM_TICK_SAMPLES: usize = 80;
const RANDOM_TICK_CHUNK_RADIUS: i32 = 9;
pub const LIGHTNING_ODDS: i32 = 100000;
pub const SNOW_ODDS: i32 = 16;
pub const FROST_LIGHT_LIMIT: u8 = 10;
pub const CAVE_SOUND_LIGHT_ROLL: i32 = 8;

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub signs: HashMap<BlockPos, Sign>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<DroppedBlock>,
    pub strikes: Vec<BlockPos>,
    pub weather: Weather,
    pub rand: JavaRandom,
    pub update_lcg: i32,
    pub sound_counter: i32,
    pub skylight_subtracted: u8,
    pub scheduled_updates_are_immediate: bool,
    pub editing_blocks: bool,
    pub sound_sink: Option<Box<dyn SoundSink>>,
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
            signs: HashMap::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            strikes: Vec::new(),
            weather: Weather::default(),
            rand: JavaRandom::new(0),
            update_lcg: 0,
            sound_counter: 0,
            skylight_subtracted: 0,
            scheduled_updates_are_immediate: false,
            editing_blocks: false,
            sound_sink: None,
        }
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
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<Sign> {
        self.signs.remove(&pos)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
            id,
        );
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= CHUNK_HEIGHT {
            return 15;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return 0;
        };
        chunk.get_sky_light(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return;
        };
        chunk.set_sky_light(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return 0;
        };
        chunk.get_block_light(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return;
        };
        chunk.set_block_light(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
            value,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, CHUNK_WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, CHUNK_WIDTH) as u32,
            value,
        );
    }

    pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
        let Some(chunk) = self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return false;
        };
        let height = chunk.get_height_value(floor_mod(pos.x, CHUNK_WIDTH) as u32, floor_mod(pos.z, CHUNK_WIDTH) as u32);
        pos.y >= height as i32
    }

    pub fn chunks_exist(&self, min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> bool {
        if max_y < 0 || min_y >= CHUNK_HEIGHT {
            return false;
        }
        let mut chunk_x = floor_div(min_x, CHUNK_WIDTH);
        while chunk_x <= floor_div(max_x, CHUNK_WIDTH) {
            let mut chunk_z = floor_div(min_z, CHUNK_WIDTH);
            while chunk_z <= floor_div(max_z, CHUNK_WIDTH) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
    }

    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
        // PORT-STUB: no render access hook.
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)) else {
            return;
        };
        let local_x = floor_mod(pos.x, CHUNK_WIDTH) as u32;
        let local_z = floor_mod(pos.z, CHUNK_WIDTH) as u32;
        let local_y = pos.y as u32;
        let previous = chunk.get_block(local_x, local_y, local_z);
        let previous_meta = chunk.get_block_metadata(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        // PORT-STUB: redstone.onBlockRemoved / leaf_decay.onBlockRemoved are not
        // shimmed; rosebed-redstone and rosebed-leaf-decay drive their own World
        // shims.
        let _ = (previous, previous_meta);
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        // PORT-STUB: onBlockAdded (fluid, falling, dispenser, rail, tnt,
        // redstone) is not shimmed; only block_update's neighbour path runs.
        self.notify_block_change(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        if self.get_chunk(floor_div(pos.x, CHUNK_WIDTH), floor_div(pos.z, CHUNK_WIDTH)).is_none() {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.notify_block_change(pos);
    }

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        self.mark_changed(pos);
        let source = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, source);
    }

    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, _source: Block) {
        if self.editing_blocks {
            return;
        }
        for offset in [
            [-1, 0, 0],
            [1, 0, 0],
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
        ] {
            self.on_neighbor_block_change(pos.offset(offset[0], offset[1], offset[2]));
        }
    }

    /// PORT-STUB: only `block_update`'s half of `World.onNeighborBlockChange`;
    /// rosebed-block-update drives its own concrete World container.
    fn on_neighbor_block_change(&mut self, pos: BlockPos) {
        block_update::on_neighbor_change(self, pos);
    }

    pub fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let mut y = CHUNK_HEIGHT - 1;
        while y > 0 {
            let material = self.get_block(BlockPos::new(x, y, z)).material();
            if material.is_solid() || material.is_liquid() {
                return y + 1;
            }
            y -= 1;
        }
        -1
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Biome {
        let Some(chunk) = self.get_chunk(floor_div(x, CHUNK_WIDTH), floor_div(z, CHUNK_WIDTH)) else {
            return Biome::Plains;
        };
        let local_x = floor_mod(x, CHUNK_WIDTH) as u32;
        let local_z = floor_mod(z, CHUNK_WIDTH) as u32;
        biome::classify(
            chunk.get_temperature(local_x, local_z) as f64,
            chunk.get_humidity(local_x, local_z) as f64,
        )
    }

    pub fn can_block_be_rained_on(&self, pos: BlockPos) -> bool {
        if !self.weather.is_raining() {
            return false;
        }
        if !self.can_block_see_the_sky(pos) {
            return false;
        }
        if self.find_top_solid_block(pos.x, pos.z) > pos.y {
            return false;
        }
        self.biome_at(pos.x, pos.z).can_spawn_lightning_bolt()
    }

    pub fn play_sound_effect(&mut self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        let Some(sink) = &mut self.sound_sink else {
            return;
        };
        sink.play_sound(sound, at, volume, pitch);
    }

    pub fn take_strikes(&self) -> &[BlockPos] {
        &self.strikes
    }

    pub fn clear_strikes(&mut self) {
        self.strikes.clear();
    }

    fn settle_frost(&mut self, x: i32, z: i32) {
        if !self.biome_at(x, z).snows() {
            return;
        }

        let y = self.find_top_solid_block(x, z);
        if y < 0 || y >= CHUNK_HEIGHT {
            return;
        }
        if self.get_block_light(BlockPos::new(x, y, z)) >= FROST_LIGHT_LIMIT {
            return;
        }

        let below = self.get_block(BlockPos::new(x, y - 1, z));
        if self.weather.is_raining()
            && self.get_block(BlockPos::new(x, y, z)) == Block::air
            && block_update::can_stay_at(self, BlockPos::new(x, y, z), Block::snow_layer)
            && below != Block::air
            && below != Block::ice
            && below.material().is_solid()
        {
            self.set_block_with_notify(BlockPos::new(x, y, z), Block::snow_layer);
        }

        if below == Block::stationary_water
            && self.get_block_metadata(BlockPos::new(x, y - 1, z)) == 0
        {
            self.set_block_with_notify(BlockPos::new(x, y - 1, z), Block::ice);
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

                if self.sound_counter == 0 {
                    self.play_cave_ambience(chunk_x, chunk_z);
                }

                if self.rand.next_int_bound(LIGHTNING_ODDS) == 0
                    && self.weather.is_thundering()
                    && self.weather.is_raining()
                {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let strike_x = chunk_x * CHUNK_WIDTH + (bits & 15);
                    let strike_z = chunk_z * CHUNK_WIDTH + ((bits >> 8) & 15);
                    let strike_y = self.find_top_solid_block(strike_x, strike_z);
                    if self.can_block_be_rained_on(BlockPos::new(strike_x, strike_y, strike_z)) {
                        self.strikes.push(BlockPos::new(strike_x, strike_y, strike_z));
                        self.weather.flash = FLASH_TICKS;
                    }
                }

                if self.rand.next_int_bound(SNOW_ODDS) == 0 {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let local_x = (bits & 15) as u32;
                    let local_z = ((bits >> 8) & 15) as u32;
                    self.settle_frost(
                        chunk_x * CHUNK_WIDTH + local_x as i32,
                        chunk_z * CHUNK_WIDTH + local_z as i32,
                    );
                }

                // The Zig source prefetches the blocks the sampler is about to
                // touch; Rust has no equivalent hint, so the same LCG walk is
                // kept only to mirror the original control flow. It reads a
                // local copy of update_lcg and never writes it back.

                for _ in 0..RANDOM_TICK_SAMPLES {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let local_x = (bits & 15) as u32;
                    let local_z = ((bits >> 8) & 15) as u32;
                    let local_y = ((bits >> 16) & 127) as u32;
                    let sampled = self.chunks[&(chunk_x, chunk_z)].get_block(local_x, local_y, local_z);
                    let at = BlockPos::new(
                        chunk_x * CHUNK_WIDTH + local_x as i32,
                        local_y as i32,
                        chunk_z * CHUNK_WIDTH + local_z as i32,
                    );

                    if sampled == Block::leaves {
                        // PORT-STUB: leaf_decay is not shimmed; rosebed-leaf-decay
                        // drives its own World container.
                        continue;
                    }
                    if let Some(hook) = block::behavior_def(sampled).on_random_tick {
                        hook(self, at, sampled);
                    }
                }
            }
        }
    }

    /// PORT-STUB: the random-draw part of `playCaveAmbience` is kept so the
    /// RNG stream stays aligned; the sound itself never plays without an
    /// entity probe (the real World has one, this shim has no entity layer).
    fn play_cave_ambience(&mut self, chunk_x: i32, chunk_z: i32) {
        self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
        let bits = self.update_lcg >> 2;
        let local_x = (bits & 15) as u32;
        let local_z = ((bits >> 8) & 15) as u32;
        let local_y = ((bits >> 16) & 127) as u32;

        let Some(chunk) = self.chunks.get(&(chunk_x, chunk_z)) else {
            return;
        };
        let sampled = chunk.get_block(local_x, local_y, local_z);
        let sky_light = chunk.get_sky_light(local_x, local_y, local_z);
        let block_light = chunk.get_block_light(local_x, local_y, local_z);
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
        // PORT-STUB: no entity probe exists, so there is no listener to play for.
    }
}
