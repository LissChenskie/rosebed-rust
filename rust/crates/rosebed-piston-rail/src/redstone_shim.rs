// PORT-STUB: Minimal extraction of `src/world/redstone.zig` covering exactly
// the power queries, torch notifications and rail neighbour logic that
// `piston.zig` and `rail.zig` (and their tests) drive. Wire propagation,
// repeaters, torch ticking, doors, dispensers and notes are omitted; the full
// port lives in its own crate.

use rosebed_core::world::block_pos::BlockPos;

use crate::block_shim::{self, Block, Side};
use crate::rail;
use crate::world_shim::World;

/// From `redstone.canProvidePower`.
pub fn can_provide_power(id: Block) -> bool {
    matches!(
        id,
        // PORT-STUB: redstone_wire, button and pressure plates are not in the
        // block shim.
        Block::Lever | Block::RailDetector | Block::TorchRedstoneOff | Block::TorchRedstoneOn
    )
}

/// From `redstone.torchPoweringTo`.
fn torch_powering_to(metadata: u8, side: Side) -> bool {
    match metadata {
        5 => side != Side::Up,
        3 => side != Side::South,
        4 => side != Side::North,
        1 => side != Side::East,
        2 => side != Side::West,
        _ => true,
    }
}

/// From `redstone.switchIndirectlyPoweringTo`.
fn switch_indirectly_powering_to(metadata: u8, side: Side, floor_faces_up: bool) -> bool {
    if !block_shim::is_powered(metadata) {
        return false;
    }
    match metadata & block_shim::FACING_MASK {
        6 => floor_faces_up && side == Side::Up,
        5 => side == Side::Up,
        4 => side == Side::North,
        3 => side == Side::South,
        2 => side == Side::West,
        1 => side == Side::East,
        _ => false,
    }
}

/// From `redstone.isPoweringTo`.
pub fn is_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    match world_map.get_block(pos) {
        // PORT-STUB: redstone_wire and repeater arms omitted.
        Block::TorchRedstoneOn => torch_powering_to(metadata, side),
        Block::Lever => block_shim::is_powered(metadata),
        Block::RailDetector => metadata & block_shim::RAIL_FLAG_BIT != 0,
        _ => false,
    }
}

/// From `redstone.isIndirectlyPoweringTo`.
pub fn is_indirectly_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    match world_map.get_block(pos) {
        // PORT-STUB: redstone_wire arm omitted.
        Block::TorchRedstoneOn | Block::TorchRedstoneOff => {
            side == Side::Down && is_powering_to(world_map, pos, side)
        }
        Block::RailDetector => metadata & block_shim::RAIL_FLAG_BIT != 0 && side == Side::Up,
        Block::Lever => switch_indirectly_powering_to(metadata, side, true),
        _ => false,
    }
}

/// From `redstone.isBlockGettingPowered`.
pub fn is_block_getting_powered(world_map: &World, pos: BlockPos) -> bool {
    is_indirectly_powering_to(world_map, pos.offset(0, -1, 0), Side::Down)
        || is_indirectly_powering_to(world_map, pos.offset(0, 1, 0), Side::Up)
        || is_indirectly_powering_to(world_map, pos.offset(0, 0, -1), Side::North)
        || is_indirectly_powering_to(world_map, pos.offset(0, 0, 1), Side::South)
        || is_indirectly_powering_to(world_map, pos.offset(-1, 0, 0), Side::West)
        || is_indirectly_powering_to(world_map, pos.offset(1, 0, 0), Side::East)
}

/// From `redstone.isBlockIndirectlyProvidingPowerTo`.
pub fn is_block_indirectly_providing_power_to(
    world_map: &World,
    pos: BlockPos,
    side: Side,
) -> bool {
    if world_map.get_block(pos).is_normal_cube() {
        return is_block_getting_powered(world_map, pos);
    }
    is_powering_to(world_map, pos, side)
}

/// From `redstone.isBlockIndirectlyGettingPowered`.
pub fn is_block_indirectly_getting_powered(world_map: &World, pos: BlockPos) -> bool {
    is_block_indirectly_providing_power_to(world_map, pos.offset(0, -1, 0), Side::Down)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 1, 0), Side::Up)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, -1), Side::North)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, 1), Side::South)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(-1, 0, 0), Side::West)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(1, 0, 0), Side::East)
}

/// From `redstone.notifyAttachment`.
fn notify_attachment(world_map: &mut World, pos: BlockPos, id: Block, facing: u8) {
    world_map.notify_blocks_of_neighbor_change(pos, id);
    match facing {
        1 => world_map.notify_blocks_of_neighbor_change(pos.offset(-1, 0, 0), id),
        2 => world_map.notify_blocks_of_neighbor_change(pos.offset(1, 0, 0), id),
        3 => world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, -1), id),
        4 => world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, 1), id),
        _ => world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id),
    }
}

/// From `redstone.notifyAround`.
fn notify_around(world_map: &mut World, pos: BlockPos, id: Block) {
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(-1, 0, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(1, 0, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, -1), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, 1), id);
}

/// From `redstone.onBlockAdded` (only the branches the shim's ids can hit).
pub fn on_block_added(world_map: &mut World, pos: BlockPos, id: Block) {
    match id {
        // PORT-STUB: redstone_wire and repeater arms omitted.
        Block::TorchRedstoneOn => notify_around(world_map, pos, id),
        Block::Piston | Block::PistonSticky => crate::piston::on_block_added(world_map, pos),
        _ => {}
    }
}

/// From `redstone.onBlockRemoved` (only the branches the shim's ids can hit).
pub fn on_block_removed(world_map: &mut World, pos: BlockPos, id: Block, metadata: u8) {
    match id {
        // PORT-STUB: redstone_wire, button and pressure plate arms omitted.
        Block::TorchRedstoneOn => notify_around(world_map, pos, id),
        Block::Lever => {
            if !block_shim::is_powered(metadata) {
                return;
            }
            notify_attachment(world_map, pos, id, metadata & block_shim::FACING_MASK);
        }
        Block::PistonHead => crate::piston::on_head_removed(world_map, pos, metadata),
        _ => {}
    }
}

/// From `redstone.onNeighborChange` (only the branches the shim's ids can hit).
pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos, source: Block) {
    let id = world_map.get_block(pos);
    match id {
        // PORT-STUB: redstone_wire, torch/repeater scheduling, doors, trapdoors,
        // dispensers and note blocks are omitted.
        Block::Rail | Block::RailPowered | Block::RailDetector => {
            rail_neighbor_change(world_map, pos, id, source)
        }
        Block::Piston | Block::PistonSticky => crate::piston::on_neighbor_change(world_map, pos),
        Block::PistonHead => crate::piston::on_head_neighbor_change(world_map, pos),
        _ => {}
    }
}

/// From `redstone.railIsPowered`.
fn rail_is_powered(world_map: &World, pos: BlockPos) -> bool {
    is_block_indirectly_getting_powered(world_map, pos)
        || is_block_indirectly_getting_powered(world_map, pos.offset(0, 1, 0))
}

/// From `redstone.poweredRailChain`.
fn powered_rail_chain(
    world_map: &World,
    pos: BlockPos,
    metadata: u8,
    ahead: bool,
    depth: u8,
) -> bool {
    if depth >= 8 {
        return false;
    }

    let mut cx = pos.x;
    let mut cy = pos.y;
    let mut cz = pos.z;
    let mut shape = metadata & block_shim::RAIL_SHAPE_MASK;
    let mut level = true;

    match shape {
        0 => {
            if ahead {
                cz += 1;
            } else {
                cz -= 1;
            }
        }
        1 => {
            if ahead {
                cx -= 1;
            } else {
                cx += 1;
            }
        }
        2 => {
            if ahead {
                cx -= 1;
            } else {
                cx += 1;
                cy += 1;
                level = false;
            }
            shape = 1;
        }
        3 => {
            if ahead {
                cx -= 1;
                cy += 1;
                level = false;
            } else {
                cx += 1;
            }
            shape = 1;
        }
        4 => {
            if ahead {
                cz += 1;
            } else {
                cz -= 1;
                cy += 1;
                level = false;
            }
            shape = 0;
        }
        5 => {
            if ahead {
                cz += 1;
                cy += 1;
                level = false;
            } else {
                cz -= 1;
            }
            shape = 0;
        }
        _ => {}
    }

    if powered_rail_link(world_map, BlockPos::new(cx, cy, cz), ahead, depth, shape) {
        return true;
    }
    level
        && powered_rail_link(
            world_map,
            BlockPos::new(cx, cy - 1, cz),
            ahead,
            depth,
            shape,
        )
}

/// From `redstone.poweredRailLink`.
fn powered_rail_link(world_map: &World, pos: BlockPos, ahead: bool, depth: u8, axis: u8) -> bool {
    if world_map.get_block(pos) != Block::RailPowered {
        return false;
    }

    let metadata = world_map.get_block_metadata(pos);
    let shape = metadata & block_shim::RAIL_SHAPE_MASK;
    if axis == 1 && (shape == 0 || shape == 4 || shape == 5) {
        return false;
    }
    if axis == 0 && (shape == 1 || shape == 2 || shape == 3) {
        return false;
    }

    if metadata & block_shim::RAIL_FLAG_BIT == 0 {
        return false;
    }
    if rail_is_powered(world_map, pos) {
        return true;
    }
    powered_rail_chain(world_map, pos, metadata, ahead, depth + 1)
}

/// From `redstone.railNeighborChange`.
fn rail_neighbor_change(world_map: &mut World, pos: BlockPos, id: Block, source: Block) {
    if !rail::can_stay(world_map, pos) {
        return;
    }

    if id == Block::RailPowered {
        let metadata = world_map.get_block_metadata(pos);
        let shape = metadata & block_shim::RAIL_SHAPE_MASK;
        let live = rail_is_powered(world_map, pos)
            || powered_rail_chain(world_map, pos, metadata, true, 0)
            || powered_rail_chain(world_map, pos, metadata, false, 0);

        let mut changed = false;
        if live && metadata & block_shim::RAIL_FLAG_BIT == 0 {
            world_map.set_block_metadata_with_notify(pos, shape | block_shim::RAIL_FLAG_BIT);
            changed = true;
        } else if !live && metadata & block_shim::RAIL_FLAG_BIT != 0 {
            world_map.set_block_metadata_with_notify(pos, shape);
            changed = true;
        }

        if changed {
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
            if block_shim::rail_is_sloped(shape) {
                world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), id);
            }
        }
        return;
    }

    if id != Block::Rail {
        return;
    }
    if !can_provide_power(source) {
        return;
    }

    let logic = rail::Logic::at(world_map, pos);
    if logic.adjacent_tracks(world_map) != 3 {
        return;
    }
    rail::refresh_at(world_map, pos, false);
}
