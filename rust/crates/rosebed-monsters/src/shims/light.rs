//! Thin adapter onto the real `rosebed-light` engine.
//!
//! `rosebed-light` is the real port of `light.zig`, but its functions take the
//! crate's own `world` container: it cannot name `rosebed-world::World`
//! because `rosebed-world` depends on it. Brightness lookups are therefore
//! done against `World`'s stored light levels here, and the relight entry
//! point is delegated to `rosebed-world`'s `light_bridge`, which hands the
//! chunk neighbourhood to the real engine.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::world::World;

pub use rosebed_light::light::{MAX_LEVEL, brightness_table};

pub fn level_at(world: &World, pos: BlockPos) -> u8 {
    let sky = world
        .get_sky_light(pos)
        .saturating_sub(world.skylight_subtracted);
    sky.max(world.get_block_light(pos))
}

pub fn brightness_at(world: &World, pos: BlockPos, minimum: u8) -> f32 {
    world.brightness[level_at(world, pos).max(minimum) as usize]
}

pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    rosebed_world::light_bridge::relight_chunk(world, chunk_x, chunk_z);
}
