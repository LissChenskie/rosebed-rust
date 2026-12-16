//! Adapter over the real `rosebed_decorate::decorate` port.
//!
//! The placers run against the decorate crate's own `World`/`Chunk` shim, so
//! the bridge mirrors this crate's chunks in, runs the real routine and copies
//! the blocks and metadata back. `tree_count_for` is pure and is forwarded
//! directly. See [`super::bridge`].

use rosebed_core::world::java_random::JavaRandom;
use rosebed_worldgen::biome::Biome;

use super::bridge;
use super::world::World;

pub fn tree_count_for(rand: &mut JavaRandom, density_noise: f64, surface_biome: Biome) -> i32 {
    rosebed_decorate::decorate::tree_count_for(
        rand,
        density_noise,
        bridge::to_decorate_biome(surface_biome),
    )
}

pub fn generate_clay_patches(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
) {
    let mut mirror = bridge::decorate_world_from(world_map);
    rosebed_decorate::decorate::generate_clay_patches(&mut mirror, chunk_x, chunk_z, rand);
    bridge::copy_back_from_decorate(world_map, &mirror);
}

pub fn generate_ore_veins(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
) {
    let mut mirror = bridge::decorate_world_from(world_map);
    rosebed_decorate::decorate::generate_ore_veins(&mut mirror, chunk_x, chunk_z, rand);
    bridge::copy_back_from_decorate(world_map, &mirror);
}

pub fn generate_trees(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
    count: i32,
) {
    let mut mirror = bridge::decorate_world_from(world_map);
    rosebed_decorate::decorate::generate_trees(
        &mut mirror,
        chunk_x,
        chunk_z,
        rand,
        bridge::to_decorate_biome(surface_biome),
        count,
    );
    bridge::copy_back_from_decorate(world_map, &mirror);
}

pub fn generate_surface_plants(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
) {
    let mut mirror = bridge::decorate_world_from(world_map);
    rosebed_decorate::decorate::generate_surface_plants(
        &mut mirror,
        chunk_x,
        chunk_z,
        rand,
        bridge::to_decorate_biome(surface_biome),
    );
    bridge::copy_back_from_decorate(world_map, &mirror);
}
