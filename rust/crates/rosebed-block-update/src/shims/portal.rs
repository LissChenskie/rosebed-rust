//! PORT-STUB: stands in for `src/world/portal.zig`.
//!
//! Only `onNeighborChange` is extracted: `block_update.zig` hands neighbor
//! changes on portal blocks to the portal module, which tears down portal
//! blocks whose frame is gone. `rosebed-nether` is the real port, but its
//! `portal` module drives that crate's own world shim, so this local copy is
//! kept for this crate's `World` container.

#![allow(non_upper_case_globals)]

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::world::World;

pub const frame_width: i32 = 2;
pub const frame_height: i32 = 3;

fn block_at(world: &World, pos: BlockPos) -> Block {
    world.get_block(pos)
}

fn set_block_at(world: &mut World, pos: BlockPos, id: Block) {
    world.set_block_with_notify(pos, id);
}

pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
    let mut side_x: i32 = 0;
    let mut side_z: i32 = 1;
    if block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world, pos.offset(1, 0, 0)) == Block::portal
    {
        side_x = 1;
        side_z = 0;
    }

    let mut foot = pos;
    while block_at(world, foot.offset(0, -1, 0)) == Block::portal {
        foot = foot.offset(0, -1, 0);
    }

    if block_at(world, foot.offset(0, -1, 0)) != Block::obsidian {
        set_block_at(world, pos, Block::air);
        return;
    }

    let mut height: i32 = 1;
    while height < 4 && block_at(world, foot.offset(0, height, 0)) == Block::portal {
        height += 1;
    }

    if height != frame_height || block_at(world, foot.offset(0, height, 0)) != Block::obsidian {
        set_block_at(world, pos, Block::air);
        return;
    }

    let along_x = block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world, pos.offset(1, 0, 0)) == Block::portal;
    let along_z = block_at(world, pos.offset(0, 0, -1)) == Block::portal
        || block_at(world, pos.offset(0, 0, 1)) == Block::portal;
    if along_x && along_z {
        set_block_at(world, pos, Block::air);
        return;
    }

    let forward_framed = block_at(world, pos.offset(side_x, 0, side_z)) == Block::obsidian
        && block_at(world, pos.offset(-side_x, 0, -side_z)) == Block::portal;
    let backward_framed = block_at(world, pos.offset(-side_x, 0, -side_z)) == Block::obsidian
        && block_at(world, pos.offset(side_x, 0, side_z)) == Block::portal;
    if !forward_framed && !backward_framed {
        set_block_at(world, pos, Block::air);
    }
}
