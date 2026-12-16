//! PORT-STUB: stands in for `src/world/light.zig`.
//!
//! Only `levelAt` (and the two helpers it calls) is extracted; the skylight
//! propagation, opacity table and brightness math the rest of `light.zig`
//! provides are not needed by `block_update.zig`.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::Block;
use crate::shims::world::World;

fn stored_level_at(world: &World, pos: BlockPos) -> u8 {
    let sky = world
        .get_sky_light(pos)
        .saturating_sub(world.skylight_subtracted);
    sky.max(world.get_block_light(pos))
}

fn borrows_neighbor_light(id: Block) -> bool {
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world: &World, pos: BlockPos) -> u8 {
    if !borrows_neighbor_light(world.get_block(pos)) {
        return stored_level_at(world, pos);
    }
    let mut level = stored_level_at(world, pos.offset(0, 1, 0));
    level = level.max(stored_level_at(world, pos.offset(1, 0, 0)));
    level = level.max(stored_level_at(world, pos.offset(-1, 0, 0)));
    level = level.max(stored_level_at(world, pos.offset(0, 0, 1)));
    level = level.max(stored_level_at(world, pos.offset(0, 0, -1)));
    level
}
