//! PORT-STUB: the `decorate.zig` pieces `NetherGenerator.decorateChunk`
//! touches, extracted from `src/world/gen/decorate.zig`.
//!
//! `rosebed-decorate` is the real port and uses the real `rosebed-chunk`
//! column, but its functions take the concrete local `World` type it defines,
//! so they cannot be called with this crate's world. Kept until the decorate
//! world seam is the real one.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::block::Block;
use crate::shim::light;
use crate::shim::world::World;

pub fn mushroom_can_stay_at(world: &World, pos: BlockPos) -> bool {
    if light::column_sky_light(world, pos) >= 13 {
        return false;
    }
    world.get_block(pos.offset(0, -1, 0)).is_opaque()
}

pub fn generate_flower_patch(
    world: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
    flower_id: Block,
    stay_check: fn(&World, BlockPos) -> bool,
) {
    for _ in 0..64 {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if wy < 1 || wy >= 128 {
            continue;
        }
        if world.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        if !stay_check(world, BlockPos::new(wx, wy, wz)) {
            continue;
        }
        world.set_block(BlockPos::new(wx, wy, wz), flower_id);
    }
}
