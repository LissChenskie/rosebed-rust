//! PORT-STUB: `springs.generateHell`, extracted from
//! `src/world/gen/springs.zig`.
//!
//! The overworld `generate` is not included because `NetherGenerator` only
//! places hell springs.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::Block;
use crate::shim::world::World;

pub fn generate_hell(world: &mut World, pos: BlockPos, liquid_id: Block) {
    if world.get_block(pos.offset(0, 1, 0)) != Block::Netherrack {
        return;
    }

    let current = world.get_block(pos);
    if current != Block::Air && current != Block::Netherrack {
        return;
    }

    let mut netherrack_sides: u32 = 0;
    let mut open_sides: u32 = 0;
    for (dx, dy, dz) in [
        (-1, 0, 0),
        (1, 0, 0),
        (0, 0, -1),
        (0, 0, 1),
        (0, -1, 0),
    ] {
        let neighbor = world.get_block(pos.offset(dx, dy, dz));
        if neighbor == Block::Netherrack {
            netherrack_sides += 1;
        }
        if neighbor == Block::Air {
            open_sides += 1;
        }
    }

    if netherrack_sides != 4 || open_sides != 1 {
        return;
    }

    world.scheduled_updates_are_immediate = true;
    world.set_block_with_notify(pos, liquid_id);
    world.scheduled_updates_are_immediate = false;

    // PORT-STUB: fluid flow is not simulated, so the placed liquid stays put
    // instead of running its course as the full World would make it.
}
