//! PORT-STUB: minimal stand-in for `src/world/World.zig`.
//!
//! Covers chunk storage, block/light access, time of day, the sound sink and
//! the small pieces of world state the four monster files (and their tests)
//! reach. Fluid flow, redstone, tile entities, saving, weather ticking and
//! render access are not shimmed.

use std::cell::RefCell;
use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::weather::Weather;

pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::nbt;

pub use crate::shims::block::{Block, Id, Stack};
pub use crate::shims::entity_nbt;
pub use crate::shims::item::Item;

use crate::shims::assets;
use crate::shims::chunk::{Chunk, HEIGHT, WIDTH};
use crate::shims::light;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

/// PORT-STUB: the `World.SoundSink` interface as a Rust trait.
pub trait SoundSink {
    fn play_sound(&mut self, sound: assets::Sound, at: Vec3, volume: f32, pitch: f32);
    fn play_record(&mut self, name: Option<&[u8]>, pos: BlockPos);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    #[default]
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => amount / 3 + 1,
            Difficulty::Normal => amount,
            Difficulty::Hard => amount * 3 / 2,
        }
    }
}

pub const TICKS_PER_DAY: i64 = 24000;

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub time: i64,
    pub difficulty: Difficulty,
    pub pvp: bool,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
    /// `RefCell` stands in for the Zig sink's mutable context so `&World`
    /// users can still play sounds.
    pub sound_sink: RefCell<Option<Box<dyn SoundSink>>>,
    pub weather: Weather,
    pub has_sky: bool,
    pub rand: JavaRandom,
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
            time: 0,
            difficulty: Difficulty::Normal,
            pvp: true,
            skylight_subtracted: 0,
            brightness: light::brightness_table(0.05),
            sound_sink: RefCell::new(None),
            weather: Weather::default(),
            has_sky: true,
            rand: JavaRandom::new(0),
        }
    }

    /// PORT-STUB: `World.deinit` frees Zig arenas; Rust drops its chunks.
    pub fn deinit(&mut self) {}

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

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::Air;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return Block::Air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
            id,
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
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_light(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
            value,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
            value,
        );
    }

    pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) else {
            return false;
        };
        let height = chunk.get_height_value(
            floor_mod(pos.x, WIDTH as i32) as usize,
            floor_mod(pos.z, WIDTH as i32) as usize,
        );
        pos.y >= height as i32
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

    pub fn play_sound_effect(&self, at: Vec3, sound: assets::Sound, volume: f32, pitch: f32) {
        if let Some(sink) = self.sound_sink.borrow_mut().as_mut() {
            sink.play_sound(sound, at, volume, pitch);
        }
    }

    pub fn play_record(&self, name: Option<&[u8]>, pos: BlockPos) {
        if let Some(sink) = self.sound_sink.borrow_mut().as_mut() {
            sink.play_record(name, pos);
        }
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block(pos, id);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        self.set_block(pos, id);
        self.set_block_metadata(pos, meta);
    }

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
    }

    pub fn set_time(&mut self, time: i64) {
        self.time = time;
    }

    pub fn celestial_angle(&self, partial_ticks: f32) -> f32 {
        let day_time = self.time.rem_euclid(TICKS_PER_DAY) as f32;
        let mut fraction = (day_time + partial_ticks) / TICKS_PER_DAY as f32 - 0.25;
        if fraction < 0.0 {
            fraction += 1.0;
        }
        if fraction > 1.0 {
            fraction -= 1.0;
        }

        let linear = fraction;
        let eased: f32 = 1.0 - (((linear as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
        linear + (eased - linear) / 3.0
    }

    pub fn calculate_skylight_subtracted(&self, partial_ticks: f32) -> u8 {
        let angle = self.celestial_angle(partial_ticks);
        let darkness =
            (1.0 - (util::cos(angle * std::f32::consts::PI * 2.0) * 2.0 + 0.5)).clamp(0.0, 1.0);

        let mut daylight: f64 = 1.0 - darkness as f64;
        daylight *= 1.0 - (self.weather.rain_strength(partial_ticks) * 5.0) as f64 / 16.0;
        daylight *= 1.0 - (self.weather.thunder_strength(partial_ticks) * 5.0) as f64 / 16.0;
        ((1.0 - daylight) * 11.0) as u8
    }

    pub fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let mut y = HEIGHT as i32 - 1;
        while y > 0 {
            let block = self.get_block(BlockPos::new(x, y, z));
            if block.is_solid() || block.is_liquid() {
                return y + 1;
            }
            y -= 1;
        }
        -1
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
        // PORT-STUB: biome lightning checks are not shimmed.
        true
    }
}
