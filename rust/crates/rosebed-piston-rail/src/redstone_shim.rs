// PORT-STUB: Local extraction of `src/world/redstone.zig` covering the power
// queries, wire propagation, the cheap notification arms and the rail
// neighbour logic that `piston.zig` and `rail.zig` (and their tests) drive.
// The remaining arms (torch/repeater ticking, doors, trapdoors, dispensers and
// notes) need world machinery this shim does not carry; the full port lives in
// `rosebed-redstone`, which drives a wrapper over the real
// `rosebed-world::World` (and `rosebed-world` depends on this crate, so it
// cannot be pulled in here).

use std::cell::Cell;

use rosebed_core::world::block_pos::BlockPos;

use crate::block_shim::{self, Block, Side};
use crate::rail;
use crate::world_shim::World;

thread_local! {
    static WIRES_PROVIDE_POWER: Cell<bool> = const { Cell::new(true) };
}

/// From `redstone.wires_provide_power`.
fn wires_provide_power() -> bool {
    WIRES_PROVIDE_POWER.with(Cell::get)
}

fn set_wires_provide_power(value: bool) {
    WIRES_PROVIDE_POWER.with(|cell| cell.set(value));
}

/// From `redstone.repeater_output_code`.
const REPEATER_OUTPUT_CODE: [u8; 4] = [2, 3, 0, 1];

/// From `redstone.canProvidePower`.
pub fn can_provide_power(id: Block) -> bool {
    match id {
        Block::redstone_wire => wires_provide_power(),
        Block::lever
        | Block::button
        | Block::pressure_plate_stone
        | Block::pressure_plate_planks
        | Block::rail_detector
        | Block::torch_redstone_off
        | Block::torch_redstone_on => true,
        _ => false,
    }
}

/// From `redstone.isPowerProviderOrWire`.
fn is_power_provider_or_wire(world_map: &World, pos: BlockPos, code: Option<u8>) -> bool {
    let id = world_map.get_block(pos);
    if id == Block::redstone_wire {
        return true;
    }
    if id == Block::air {
        return false;
    }
    if can_provide_power(id) {
        return true;
    }
    if !id.is_repeater() {
        return false;
    }
    let Some(want) = code else {
        return false;
    };
    want == REPEATER_OUTPUT_CODE[block_shim::repeater_facing(world_map.get_block_metadata(pos)) as usize]
}

/// From `redstone.WireConnections`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireConnections {
    pub west: bool,
    pub east: bool,
    pub north: bool,
    pub south: bool,
}

/// From `redstone.wireConnections`.
pub fn wire_connections(world_map: &World, pos: BlockPos) -> WireConnections {
    let mut links = WireConnections {
        west: is_power_provider_or_wire(world_map, pos.offset(-1, 0, 0), Some(1))
            || (!world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
                && is_power_provider_or_wire(world_map, pos.offset(-1, -1, 0), None)),
        east: is_power_provider_or_wire(world_map, pos.offset(1, 0, 0), Some(3))
            || (!world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube()
                && is_power_provider_or_wire(world_map, pos.offset(1, -1, 0), None)),
        north: is_power_provider_or_wire(world_map, pos.offset(0, 0, -1), Some(2))
            || (!world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube()
                && is_power_provider_or_wire(world_map, pos.offset(0, -1, -1), None)),
        south: is_power_provider_or_wire(world_map, pos.offset(0, 0, 1), Some(0))
            || (!world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube()
                && is_power_provider_or_wire(world_map, pos.offset(0, -1, 1), None)),
    };

    if !world_map.get_block(pos.offset(0, 1, 0)).is_normal_cube() {
        if world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
            && is_power_provider_or_wire(world_map, pos.offset(-1, 1, 0), None)
        {
            links.west = true;
        }
        if world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube()
            && is_power_provider_or_wire(world_map, pos.offset(1, 1, 0), None)
        {
            links.east = true;
        }
        if world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube()
            && is_power_provider_or_wire(world_map, pos.offset(0, 1, -1), None)
        {
            links.north = true;
        }
        if world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube()
            && is_power_provider_or_wire(world_map, pos.offset(0, 1, 1), None)
        {
            links.south = true;
        }
    }

    links
}

/// From `redstone.wirePoweringTo`.
fn wire_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    if !wires_provide_power() {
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

/// From `redstone.repeaterPoweringTo`.
fn repeater_powering_to(metadata: u8, side: Side) -> bool {
    match block_shim::repeater_facing(metadata) {
        0 => side == Side::South,
        1 => side == Side::West,
        2 => side == Side::North,
        _ => side == Side::East,
    }
}

/// From `redstone.switchIndirectlyPoweringTo`.
fn switch_indirectly_powering_to(metadata: u8, side: Side, floor_faces_up: bool) -> bool {
    if !block_shim::is_powered(metadata) {
        return false;
    }
    match metadata & block_shim::facing_mask {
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
        Block::redstone_wire => wire_powering_to(world_map, pos, side),
        Block::torch_redstone_on => torch_powering_to(metadata, side),
        Block::lever | Block::button => block_shim::is_powered(metadata),
        Block::rail_detector => metadata & block_shim::rail_flag_bit != 0,
        Block::pressure_plate_stone | Block::pressure_plate_planks => metadata > 0,
        Block::repeater_on => repeater_powering_to(metadata, side),
        _ => false,
    }
}

/// From `redstone.isIndirectlyPoweringTo`.
pub fn is_indirectly_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    match world_map.get_block(pos) {
        Block::redstone_wire => wire_powering_to(world_map, pos, side),
        Block::torch_redstone_on | Block::torch_redstone_off => {
            side == Side::Down && is_powering_to(world_map, pos, side)
        }
        Block::rail_detector => metadata & block_shim::rail_flag_bit != 0 && side == Side::Up,
        Block::lever => switch_indirectly_powering_to(metadata, side, true),
        Block::button => switch_indirectly_powering_to(metadata, side, false),
        Block::pressure_plate_stone | Block::pressure_plate_planks => metadata != 0 && side == Side::Up,
        Block::repeater_on => repeater_powering_to(metadata, side),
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

struct Propagation<'a> {
    world_map: &'a mut World,
    pending: Vec<BlockPos>,
    queued: std::collections::HashSet<BlockPos>,
}

impl Propagation<'_> {
    fn queue(&mut self, pos: BlockPos) {
        if !self.queued.insert(pos) {
            return;
        }
        self.pending.push(pos);
    }
}

/// From `redstone.maxCurrentStrength`.
fn max_current_strength(world_map: &World, pos: BlockPos, current: i32) -> i32 {
    if world_map.get_block(pos) != Block::redstone_wire {
        return current;
    }
    let strength: i32 = i32::from(world_map.get_block_metadata(pos));
    strength.max(current)
}

/// From `redstone.sideStep`.
fn side_step(index: usize, x: i32, z: i32) -> [i32; 2] {
    match index {
        0 => [x - 1, z],
        1 => [x + 1, z],
        2 => [x, z - 1],
        _ => [x, z + 1],
    }
}

/// From `redstone.updateStrength`.
fn update_strength(prop: &mut Propagation, pos: BlockPos, from: BlockPos) {
    let before = prop.world_map.get_block_metadata(pos);
    let strength: u8;

    set_wires_provide_power(false);
    let forced = is_block_indirectly_getting_powered(prop.world_map, pos);
    set_wires_provide_power(true);

    if forced {
        strength = 15;
    } else {
        let mut best: i32 = 0;
        for index in 0..4 {
            let step = side_step(index, pos.x, pos.z);
            let side = BlockPos::new(step[0], pos.y, step[1]);

            if side != from {
                best = max_current_strength(prop.world_map, side, best);
            }

            if prop.world_map.get_block(side).is_normal_cube()
                && !prop.world_map.get_block(pos.offset(0, 1, 0)).is_normal_cube()
            {
                let above = side.offset(0, 1, 0);
                if above != from {
                    best = max_current_strength(prop.world_map, above, best);
                }
            } else if !prop.world_map.get_block(side).is_normal_cube() {
                let below = side.offset(0, -1, 0);
                if below != from {
                    best = max_current_strength(prop.world_map, below, best);
                }
            }
        }
        strength = if best > 0 { (best - 1) as u8 } else { 0 };
    }

    if before == strength {
        return;
    }

    prop.world_map.editing_blocks = true;
    prop.world_map.set_block_metadata_with_notify(pos, strength);
    prop.world_map.editing_blocks = false;

    let mut decremented: i32 = 0;
    for index in 0..4 {
        let step = side_step(index, pos.x, pos.z);
        let nx = step[0];
        let nz = step[1];
        let mut ny = pos.y - 1;
        if prop.world_map.get_block(BlockPos::new(nx, pos.y, nz)).is_normal_cube() {
            ny += 2;
        }

        let mut found = max_current_strength(prop.world_map, BlockPos::new(nx, pos.y, nz), -1);
        decremented = i32::from(prop.world_map.get_block_metadata(pos));
        if decremented > 0 {
            decremented -= 1;
        }
        if found >= 0 && found != decremented {
            update_strength(prop, BlockPos::new(nx, pos.y, nz), pos);
        }

        found = max_current_strength(prop.world_map, BlockPos::new(nx, ny, nz), -1);
        decremented = i32::from(prop.world_map.get_block_metadata(pos));
        if decremented > 0 {
            decremented -= 1;
        }
        if found >= 0 && found != decremented {
            update_strength(prop, BlockPos::new(nx, ny, nz), pos);
        }
    }

    if before == 0 || decremented == 0 {
        prop.queue(pos);
        prop.queue(pos.offset(-1, 0, 0));
        prop.queue(pos.offset(1, 0, 0));
        prop.queue(pos.offset(0, -1, 0));
        prop.queue(pos.offset(0, 1, 0));
        prop.queue(pos.offset(0, 0, -1));
        prop.queue(pos.offset(0, 0, 1));
    }
}

/// From `redstone.updateAndPropagateCurrentStrength`.
fn update_and_propagate_current_strength(world_map: &mut World, pos: BlockPos) {
    let mut prop = Propagation {
        world_map,
        pending: Vec::new(),
        queued: std::collections::HashSet::new(),
    };

    update_strength(&mut prop, pos, pos);
    let pending = std::mem::take(&mut prop.pending);
    for wire in pending {
        prop.world_map
            .notify_blocks_of_neighbor_change(wire, Block::redstone_wire);
    }
}

/// From `redstone.notifyWireNeighbors`.
fn notify_wire_neighbors(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::redstone_wire {
        return;
    }
    world_map.notify_blocks_of_neighbor_change(pos, Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(-1, 0, 0), Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(1, 0, 0), Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, -1), Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, 1), Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::redstone_wire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::redstone_wire);
}

/// From `redstone.notifyWireRing`.
fn notify_wire_ring(world_map: &mut World, pos: BlockPos) {
    notify_wire_neighbors(world_map, pos.offset(-1, 0, 0));
    notify_wire_neighbors(world_map, pos.offset(1, 0, 0));
    notify_wire_neighbors(world_map, pos.offset(0, 0, -1));
    notify_wire_neighbors(world_map, pos.offset(0, 0, 1));

    if world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube() {
        notify_wire_neighbors(world_map, pos.offset(-1, 1, 0));
    } else {
        notify_wire_neighbors(world_map, pos.offset(-1, -1, 0));
    }

    if world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube() {
        notify_wire_neighbors(world_map, pos.offset(1, 1, 0));
    } else {
        notify_wire_neighbors(world_map, pos.offset(1, -1, 0));
    }

    if world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube() {
        notify_wire_neighbors(world_map, pos.offset(0, 1, -1));
    } else {
        notify_wire_neighbors(world_map, pos.offset(0, -1, -1));
    }

    if world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube() {
        notify_wire_neighbors(world_map, pos.offset(0, 1, 1));
    } else {
        notify_wire_neighbors(world_map, pos.offset(0, -1, 1));
    }
}

/// From `redstone.onBlockAdded` (only the branches the shim's ids can hit).
pub fn on_block_added(world_map: &mut World, pos: BlockPos, id: Block) {
    match id {
        Block::redstone_wire => {
            update_and_propagate_current_strength(world_map, pos);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::redstone_wire);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::redstone_wire);
            notify_wire_ring(world_map, pos);
        }
        Block::torch_redstone_on => notify_around(world_map, pos, id),
        Block::repeater_off | Block::repeater_on => notify_around(world_map, pos, id),
        Block::piston | Block::piston_sticky => crate::piston::on_block_added(world_map, pos),
        _ => {}
    }
}

/// From `redstone.onBlockRemoved` (only the branches the shim's ids can hit).
pub fn on_block_removed(world_map: &mut World, pos: BlockPos, id: Block, metadata: u8) {
    match id {
        Block::redstone_wire => {
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::redstone_wire);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::redstone_wire);
            update_and_propagate_current_strength(world_map, pos);
            notify_wire_ring(world_map, pos);
        }
        Block::torch_redstone_on => notify_around(world_map, pos, id),
        Block::lever | Block::button => {
            if !block_shim::is_powered(metadata) {
                return;
            }
            notify_attachment(world_map, pos, id, metadata & block_shim::facing_mask);
        }
        Block::pressure_plate_stone | Block::pressure_plate_planks => {
            if metadata == 0 {
                return;
            }
            world_map.notify_blocks_of_neighbor_change(pos, id);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
        }
        Block::piston_head => crate::piston::on_head_removed(world_map, pos, metadata),
        _ => {}
    }
}

/// From `redstone.onNeighborChange` (only the branches the shim's ids can hit).
pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos, source: Block) {
    let id = world_map.get_block(pos);
    match id {
        Block::redstone_wire => update_and_propagate_current_strength(world_map, pos),
        // PORT-STUB: the torch/repeater scheduling, door, trapdoor, dispenser
        // and note-block arms are omitted. They need the shim World to carry
        // a scheduled-update queue, entity probes and typed tile entities;
        // `rosebed-redstone` ports them against its wrapper over
        // `rosebed-world::World`.
        Block::rail | Block::rail_powered | Block::rail_detector => {
            rail_neighbor_change(world_map, pos, id, source)
        }
        Block::piston | Block::piston_sticky => crate::piston::on_neighbor_change(world_map, pos),
        Block::piston_head => crate::piston::on_head_neighbor_change(world_map, pos),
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
    let mut shape = metadata & block_shim::rail_shape_mask;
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
    if world_map.get_block(pos) != Block::rail_powered {
        return false;
    }

    let metadata = world_map.get_block_metadata(pos);
    let shape = metadata & block_shim::rail_shape_mask;
    if axis == 1 && (shape == 0 || shape == 4 || shape == 5) {
        return false;
    }
    if axis == 0 && (shape == 1 || shape == 2 || shape == 3) {
        return false;
    }

    if metadata & block_shim::rail_flag_bit == 0 {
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

    if id == Block::rail_powered {
        let metadata = world_map.get_block_metadata(pos);
        let shape = metadata & block_shim::rail_shape_mask;
        let live = rail_is_powered(world_map, pos)
            || powered_rail_chain(world_map, pos, metadata, true, 0)
            || powered_rail_chain(world_map, pos, metadata, false, 0);

        let mut changed = false;
        if live && metadata & block_shim::rail_flag_bit == 0 {
            world_map.set_block_metadata_with_notify(pos, shape | block_shim::rail_flag_bit);
            changed = true;
        } else if !live && metadata & block_shim::rail_flag_bit != 0 {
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

    if id != Block::rail {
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

#[cfg(test)]
mod tests {
    use rosebed_core::world::block_pos::BlockPos;

    use crate::block_shim::Block;
    use crate::testing_shim::flat_world;

    #[test]
    fn a_redstone_torch_powers_adjacent_wire_and_removing_it_drains_it() {
        let mut w = flat_world(1);

        w.set_block_with_notify(BlockPos::new(8, 1, 8), Block::redstone_wire);
        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 1, 8)));

        w.set_block_and_metadata_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on, 5);
        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 1, 8)));

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::air);
        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 1, 8)));
    }

    #[test]
    fn wire_strength_falls_off_by_one_per_block() {
        let mut w = flat_world(1);

        w.set_block_with_notify(BlockPos::new(6, 1, 8), Block::redstone_wire);
        w.set_block_with_notify(BlockPos::new(7, 1, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 1, 8), Block::torch_redstone_on, 5);

        assert_eq!(15, w.get_block_metadata(BlockPos::new(7, 1, 8)));
        assert_eq!(14, w.get_block_metadata(BlockPos::new(6, 1, 8)));
    }
}
