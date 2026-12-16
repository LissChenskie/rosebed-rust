//! Adapter over the real `rosebed_worldgen_features::dungeons` generator.
//!
//! The real dungeon room runs against the feature crate's `World` shim; the
//! bridge mirrors this crate's chunks in and copies the room blocks back. The
//! chest contents and mob-spawner metadata live only in that shim world (this
//! crate's `World` shim models neither), so they are dropped on the way back.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use super::bridge;
use super::world::World;
use super::GenResult;

pub fn generate(world_map: &mut World, rand: &mut JavaRandom, pos: BlockPos) -> GenResult<bool> {
    let mut mirror = bridge::features_world_from(world_map);
    let generated = rosebed_worldgen_features::dungeons::generate(&mut mirror, rand, pos);
    bridge::copy_back_from_features(world_map, &mirror);
    Ok(generated)
}
