//! PORT-STUB: thin adapter onto the real `rosebed-light` engine.
//!
//! `rosebed-light` is the real port of `light.zig`, but its relight entry
//! point takes the concrete `rosebed_light::light::world::World` container:
//! that crate cannot name this `World` because it (dev-)depends on
//! `rosebed-world`, and the dependency would cycle. This adapter copies the
//! 3x3 chunk neighbourhood into a `rosebed_light` world, runs the real
//! relight, and copies the relit chunk back. No lighting logic is duplicated;
//! only the chunk-state handoff lives here.

use rosebed_chunk::chunk::Chunk;
use rosebed_light::light as engine;
use rosebed_light::light::world::World as LightWorld;

use crate::world::World;

pub fn default_brightness_table() -> [f32; 16] {
    engine::BRIGHTNESS_TABLE
}

pub fn generate_skylight_map(chunk: &mut Chunk) {
    engine::generate_skylight_map(chunk);
}

pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    if world.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }

    let mut light_world = LightWorld::new();
    for dx in -1..=1 {
        for dz in -1..=1 {
            if let Some(chunk) = world.get_chunk(chunk_x + dx, chunk_z + dz) {
                *light_world.create_chunk(chunk_x + dx, chunk_z + dz) = chunk.clone();
            }
        }
    }
    light_world.skylight_subtracted = world.skylight_subtracted;

    engine::relight_chunk(&mut light_world, chunk_x, chunk_z);

    if let Some(chunk) = light_world.get_chunk(chunk_x, chunk_z) {
        *world.get_chunk_mut(chunk_x, chunk_z).unwrap() = chunk.clone();
    }
}
