//! PORT-STUB: stands in for `src/world/light.zig`.
//!
//! Only the brightness lookup the mesher and the sign renderer use is
//! extracted: the brightness table formula and `brightnessAt`. In the
//! original `brightnessAt` is generic over anything with sky/block light and a
//! brightness table; here that is the [`LightSource`] trait, implemented for
//! the [`World`] and [`ChunkView`] shims. Light propagation, opacity and
//! skylight generation stay in the real file.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::world::{ChunkView, World};

pub const MAX_LEVEL: u8 = 15;

pub trait LightSource {
    fn get_sky_light(&self, pos: BlockPos) -> u8;
    fn get_block_light(&self, pos: BlockPos) -> u8;
    fn skylight_subtracted(&self) -> u8;
    fn brightness(&self) -> [f32; 16];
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

    fn brightness(&self) -> [f32; 16] {
        self.brightness
    }
}

impl LightSource for ChunkView<'_> {
    fn get_sky_light(&self, pos: BlockPos) -> u8 {
        ChunkView::get_sky_light(self, pos)
    }

    fn get_block_light(&self, pos: BlockPos) -> u8 {
        ChunkView::get_block_light(self, pos)
    }

    fn skylight_subtracted(&self) -> u8 {
        self.skylight_subtracted
    }

    fn brightness(&self) -> [f32; 16] {
        self.brightness
    }
}

pub fn brightness_table(ambient: f32) -> [f32; 16] {
    let mut table = [0.0f32; 16];
    for (level, entry) in table.iter_mut().enumerate() {
        let darkness = 1.0 - level as f32 / 15.0;
        *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
    }
    table
}

fn level_at(world_map: &impl LightSource, pos: BlockPos) -> u8 {
    let sky = world_map
        .get_sky_light(pos)
        .saturating_sub(world_map.skylight_subtracted());
    sky.max(world_map.get_block_light(pos))
}

pub fn brightness_at(world_map: &impl LightSource, pos: BlockPos, minimum: u8) -> f32 {
    world_map.brightness()[level_at(world_map, pos).max(minimum) as usize]
}
