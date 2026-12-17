//! PORT-STUB: `springs.generateHell`, extracted from
//! `src/world/gen/springs.zig`.
//!
//! `rosebed-worldgen-features` has the real port, but `generate_hell` takes
//! that crate's local `World` shim, so it cannot be called with this crate's
//! world. The overworld `generate` is not included because `NetherGenerator`
//! only places hell springs.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::Block;
use crate::shim::world::World;

pub fn generate_hell(world: &mut World, pos: BlockPos, liquid_id: Block) {
    if world.get_block(pos.offset(0, 1, 0)) != Block::netherrack {
        return;
    }

    let current = world.get_block(pos);
    if current != Block::air && current != Block::netherrack {
        return;
    }

    let mut netherrack_sides: u32 = 0;
    let mut open_sides: u32 = 0;
    for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0)] {
        let neighbor = world.get_block(pos.offset(dx, dy, dz));
        if neighbor == Block::netherrack {
            netherrack_sides += 1;
        }
        if neighbor == Block::air {
            open_sides += 1;
        }
    }

    if netherrack_sides != 4 || open_sides != 1 {
        return;
    }

    world.scheduled_updates_are_immediate = true;
    world.set_block_with_notify(pos, liquid_id);
    world.scheduled_updates_are_immediate = false;

    // PORT-STUB: fluid flow is not simulated because the fluid simulation in
    // `rosebed-fluid` needs the real `World` tick loop, which is unreachable
    // from here (dependency cycle); the placed liquid stays put.
}
