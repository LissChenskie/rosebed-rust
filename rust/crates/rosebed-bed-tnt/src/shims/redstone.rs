// PORT-STUB: the query half of `src/world/redstone.zig`: power-source
// classification and the "is this block powered" checks that `tnt.zig` calls.
// `rosebed-redstone` is the real port, but its entry points are typed to its own
// `redstone::world::World` (a `rosebed-world::World` wrapper that routes the
// world's notifications back into the redstone module); only
// `wire_connections` is generic over its `WorldView` trait and
// `can_provide_power` takes no world, so those two come from the real crate,
// with `WorldView` implemented for this crate's `World` below. The remaining
// query functions mirror the real ones; the update/propagation half
// (`onBlockAdded`, `updateStrength`, wire current updates, ...) is reduced to
// no-ops for the same reason.

use std::sync::atomic::{AtomicBool, Ordering};

use rosebed_core::world::block_pos::BlockPos;
use rosebed_redstone::redstone::{WorldView, wire_connections};

pub use rosebed_redstone::redstone::can_provide_power;

use crate::shims::block::{self, Block, Side};
use crate::shims::world::World;

/// `redstone.wires_provide_power`: toggled by the propagation code, which this
/// shim does not include.
static WIRES_PROVIDE_POWER: AtomicBool = AtomicBool::new(true);

impl WorldView for World {
    fn get_block(&self, pos: BlockPos) -> Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

fn wire_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    if !WIRES_PROVIDE_POWER.load(Ordering::Relaxed) {
        return false;
    }
    if world_map.get_block_metadata(pos) == 0 {
        return false;
    }
    if side == Side::Up {
        return true;
    }

    let links = wire_connections(world_map, pos);
    if !links.north && !links.east && !links.west && !links.south {
        return side != Side::Down && side != Side::Up;
    }
    match side {
        Side::North => links.north && !links.west && !links.east,
        Side::South => links.south && !links.west && !links.east,
        Side::West => links.west && !links.north && !links.south,
        Side::East => links.east && !links.north && !links.south,
        _ => false,
    }
}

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

fn repeater_powering_to(metadata: u8, side: Side) -> bool {
    match block::repeater_facing(metadata) {
        0 => side == Side::South,
        1 => side == Side::West,
        2 => side == Side::North,
        _ => side == Side::East,
    }
}

fn switch_indirectly_powering_to(metadata: u8, side: Side, floor_faces_up: bool) -> bool {
    if !block::is_powered(metadata) {
        return false;
    }
    match metadata & block::facing_mask {
        6 => floor_faces_up && side == Side::Up,
        5 => side == Side::Up,
        4 => side == Side::North,
        3 => side == Side::South,
        2 => side == Side::West,
        1 => side == Side::East,
        _ => false,
    }
}

pub fn is_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    let id = world_map.get_block(pos);
    if id == Block::redstone_wire {
        return wire_powering_to(world_map, pos, side);
    }
    if id == Block::torch_redstone_on {
        return torch_powering_to(metadata, side);
    }
    if id == Block::lever || id == Block::button {
        return block::is_powered(metadata);
    }
    if id == Block::rail_detector {
        return metadata & block::rail_flag_bit != 0;
    }
    if id == Block::pressure_plate_stone || id == Block::pressure_plate_planks {
        return metadata > 0;
    }
    if id == Block::repeater_on {
        return repeater_powering_to(metadata, side);
    }
    false
}

pub fn is_indirectly_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    let id = world_map.get_block(pos);
    if id == Block::redstone_wire {
        return WIRES_PROVIDE_POWER.load(Ordering::Relaxed)
            && wire_powering_to(world_map, pos, side);
    }
    if id == Block::torch_redstone_on || id == Block::torch_redstone_off {
        return side == Side::Down && is_powering_to(world_map, pos, side);
    }
    if id == Block::rail_detector {
        return metadata & block::rail_flag_bit != 0 && side == Side::Up;
    }
    if id == Block::lever {
        return switch_indirectly_powering_to(metadata, side, true);
    }
    if id == Block::button {
        return switch_indirectly_powering_to(metadata, side, false);
    }
    if id == Block::pressure_plate_stone || id == Block::pressure_plate_planks {
        return metadata != 0 && side == Side::Up;
    }
    if id == Block::repeater_on {
        return repeater_powering_to(metadata, side);
    }
    false
}

pub fn is_block_getting_powered(world_map: &World, pos: BlockPos) -> bool {
    is_indirectly_powering_to(world_map, pos.offset(0, -1, 0), Side::Down)
        || is_indirectly_powering_to(world_map, pos.offset(0, 1, 0), Side::Up)
        || is_indirectly_powering_to(world_map, pos.offset(0, 0, -1), Side::North)
        || is_indirectly_powering_to(world_map, pos.offset(0, 0, 1), Side::South)
        || is_indirectly_powering_to(world_map, pos.offset(-1, 0, 0), Side::West)
        || is_indirectly_powering_to(world_map, pos.offset(1, 0, 0), Side::East)
}

pub fn is_block_indirectly_providing_power_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    if world_map.get_block(pos).is_normal_cube() {
        return is_block_getting_powered(world_map, pos);
    }
    is_powering_to(world_map, pos, side)
}

pub fn is_block_indirectly_getting_powered(world_map: &World, pos: BlockPos) -> bool {
    is_block_indirectly_providing_power_to(world_map, pos.offset(0, -1, 0), Side::Down)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 1, 0), Side::Up)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, -1), Side::North)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, 1), Side::South)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(-1, 0, 0), Side::West)
        || is_block_indirectly_providing_power_to(world_map, pos.offset(1, 0, 0), Side::East)
}

// PORT-STUB: the update half of `redstone.zig` is not included: the real
// `rosebed-redstone` propagator is typed to its own `redstone::world::World`
// wrapper over `rosebed-world::World` (see the top of this file).
pub fn on_block_added(_world_map: &mut World, _pos: BlockPos, _id: Block) {}

pub fn on_block_removed(_world_map: &mut World, _pos: BlockPos, _id: Block, _metadata: u8) {}

pub fn on_neighbor_change(_world_map: &mut World, _pos: BlockPos, _source: Block) {}
