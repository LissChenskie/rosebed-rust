//! PORT-STUB: thin adapter onto the real `rosebed-light` engine.
//!
//! `rosebed-light` is the real port of `light.zig`, but its `level_at` /
//! `brightness_at` take the crate's own `rosebed_light::light::world::World`
//! container: `rosebed-light` cannot name `rosebed_world::world::World`
//! without a dependency cycle (`rosebed-world` depends on it). Copying a
//! chunk per brightness read would be far too expensive for a per-sign
//! lookup, so these two small accessors mirror the engine's reads over the
//! real `World`; the brightness ramp is the engine's own table (also stored
//! in `World::brightness`).

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::world::World;

pub use rosebed_light::light::{BRIGHTNESS_TABLE, MAX_LEVEL, brightness_table};

fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
    let sky = world_map
        .get_sky_light(pos)
        .saturating_sub(world_map.skylight_subtracted);
    sky.max(world_map.get_block_light(pos))
}

fn borrows_neighbor_light(id: Block) -> bool {
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
    if !borrows_neighbor_light(world_map.get_block(pos)) {
        return stored_level_at(world_map, pos);
    }
    let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
    level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
    level
}

pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
    world_map.brightness[level_at(world_map, pos).max(minimum).min(MAX_LEVEL) as usize]
}
