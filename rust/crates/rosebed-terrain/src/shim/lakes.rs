//! Adapter over the real `rosebed_worldgen_features::lakes` generator.
//!
//! The real lake blob runs against the feature crate's `World` shim; the bridge
//! mirrors this crate's chunks in and copies the placed blocks back. See
//! [`super::bridge`].

use rosebed_block::block::Block;
use rosebed_core::world::java_random::JavaRandom;

use super::bridge;
use super::world::World;

pub fn generate(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x_in: i32,
    y_in: i32,
    z_in: i32,
    liquid_id: Block,
) -> bool {
    let mut mirror = bridge::features_world_from(world_map);
    let placed =
        rosebed_worldgen_features::lakes::generate(&mut mirror, rand, x_in, y_in, z_in, liquid_id);
    bridge::copy_back_from_features(world_map, &mirror);
    placed
}
