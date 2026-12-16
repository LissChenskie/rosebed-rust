//! Adapter over the real `rosebed_worldgen_features::springs` generator.
//!
//! The real spring placement runs against the feature crate's `World` shim; the
//! bridge mirrors this crate's chunks in and copies the placed blocks back. See
//! [`super::bridge`].

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use super::bridge;
use super::world::World;
use super::GenResult;

pub fn generate(world_map: &mut World, pos: BlockPos, liquid_id: Block) -> GenResult<()> {
    let mut mirror = bridge::features_world_from(world_map);
    rosebed_worldgen_features::springs::generate(&mut mirror, pos, liquid_id);
    bridge::copy_back_from_features(world_map, &mirror);
    Ok(())
}
