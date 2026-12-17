//! PORT-STUB: the `src/world/portal.zig` pieces the mesher calls:
//! `spansX`, `bounds`, `facesNeighbour` and `tryCreate`.
//!
//! `rosebed-nether::portal` is the real port, and its `Block`/`Side` are now
//! re-exports of the real `rosebed-block` types, but its functions still take
//! the nether crate's own local `World` shim: the nether crate cannot depend
//! on `rosebed-world` (world -> light -> terrain -> nether is a cycle). These
//! four functions are kept as a thin adapter over the real `rosebed-world`
//! world instead.

#![allow(non_upper_case_globals)]

use rosebed_block::block::{Block, Bounds, Side, portal_bounds};
use rosebed_core::world::block_pos::BlockPos;

use super::{BlockSource, World};

pub const frame_width: i32 = 2;
pub const frame_height: i32 = 3;

fn block_at(world_map: &impl BlockSource, pos: BlockPos) -> Block {
    world_map.get_block(pos)
}

fn set_block_at(world_map: &mut World, pos: BlockPos, id: Block) {
    world_map.set_block_with_notify(pos, id);
}

pub fn spans_x(world_map: &impl BlockSource, pos: BlockPos) -> bool {
    block_at(world_map, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world_map, pos.offset(1, 0, 0)) == Block::portal
}

pub fn bounds(world_map: &impl BlockSource, pos: BlockPos) -> Bounds {
    portal_bounds(spans_x(world_map, pos))
}

pub fn faces_neighbour(world_map: &impl BlockSource, pos: BlockPos, side: Side) -> bool {
    if block_at(world_map, pos) == Block::portal {
        return false;
    }

    let along_x = (block_at(world_map, pos.offset(-1, 0, 0)) == Block::portal
        && block_at(world_map, pos.offset(-2, 0, 0)) != Block::portal)
        || (block_at(world_map, pos.offset(1, 0, 0)) == Block::portal
            && block_at(world_map, pos.offset(2, 0, 0)) != Block::portal);
    let along_z = (block_at(world_map, pos.offset(0, 0, -1)) == Block::portal
        && block_at(world_map, pos.offset(0, 0, -2)) != Block::portal)
        || (block_at(world_map, pos.offset(0, 0, 1)) == Block::portal
            && block_at(world_map, pos.offset(0, 0, 2)) != Block::portal);

    match side {
        Side::West | Side::East => along_x,
        Side::North | Side::South => along_z,
        Side::Down | Side::Up => false,
    }
}

pub fn try_create(world_map: &mut World, origin: BlockPos) -> bool {
    let mut pos = origin;

    let mut step_x: i32 = 0;
    let mut step_z: i32 = 0;
    if block_at(world_map, pos.offset(-1, 0, 0)) == Block::obsidian
        || block_at(world_map, pos.offset(1, 0, 0)) == Block::obsidian
    {
        step_x = 1;
    }
    if block_at(world_map, pos.offset(0, 0, -1)) == Block::obsidian
        || block_at(world_map, pos.offset(0, 0, 1)) == Block::obsidian
    {
        step_z = 1;
    }
    if step_x == step_z {
        return false;
    }

    if block_at(world_map, pos.offset(-step_x, 0, -step_z)) == Block::air {
        pos = pos.offset(-step_x, 0, -step_z);
    }

    let mut across: i32 = -1;
    while across <= frame_width {
        let mut up: i32 = -1;
        while up <= frame_height {
            let on_frame = across == -1 || across == frame_width || up == -1 || up == frame_height;
            if (across == -1 || across == frame_width) && (up == -1 || up == frame_height) {
                up += 1;
                continue;
            }

            let found = block_at(world_map, pos.offset(step_x * across, up, step_z * across));
            if on_frame {
                if found != Block::obsidian {
                    return false;
                }
            } else if found != Block::air && found != Block::fire {
                return false;
            }
            up += 1;
        }
        across += 1;
    }

    world_map.editing_blocks = true;

    let mut across: i32 = 0;
    while across < frame_width {
        let mut up: i32 = 0;
        while up < frame_height {
            set_block_at(
                world_map,
                pos.offset(step_x * across, up, step_z * across),
                Block::portal,
            );
            up += 1;
        }
        across += 1;
    }
    world_map.editing_blocks = false;
    true
}
