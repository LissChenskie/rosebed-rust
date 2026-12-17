//! PORT-STUB: stands in for `src/world/rail.zig`.
//!
//! Only `canStay` is extracted: `block_update.zig`'s `canStayAt` asks the rail
//! module whether a rail still has the ground and curve support it needs.
//! `rosebed-piston-rail` is the real port, but its `rail` module drives that
//! crate's own world shim, so this local copy is kept for this crate's
//! `World` container.

use rosebed_block::block;
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::world::World;

pub fn can_stay(world: &World, pos: BlockPos) -> bool {
    let id = world.get_block(pos);
    if !world.get_block(pos.offset(0, -1, 0)).is_normal_cube() {
        return false;
    }

    let shape = block::rail_shape(id, world.get_block_metadata(pos));
    match shape {
        2 => world.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
        3 => world.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
        4 => world.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
        5 => world.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
        _ => true,
    }
}
