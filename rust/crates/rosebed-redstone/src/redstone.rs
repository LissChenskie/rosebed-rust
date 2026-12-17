//! Port of `src/world/redstone.zig`.
//!
//! The redstone rules (wire power propagation, torches and burnout, repeaters,
//! buttons, pressure plates, doors/trapdoors, dispensers, detector rails and
//! ore lighting) are ported one-to-one from the Zig original. The surrounding
//! world and block subsystems are not ported yet, so this file carries local
//! shims for exactly the surface redstone.zig touches; each shim lives in the
//! `PORT-STUB`-marked modules below and is listed in the port report.

#![allow(non_upper_case_globals)]

use std::cell::Cell;

use rosebed_core::math::util::floor_double;
use rosebed_core::math::Aabb;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use self::block::Block;
use self::block::Side;
use self::world::World;

// ---------------------------------------------------------------------------
// Port of src/world/redstone.zig
// ---------------------------------------------------------------------------

thread_local! {
    static WIRES_PROVIDE_POWER: Cell<bool> = const { Cell::new(true) };
}

fn wires_provide_power() -> bool {
    WIRES_PROVIDE_POWER.with(Cell::get)
}

fn set_wires_provide_power(value: bool) {
    WIRES_PROVIDE_POWER.with(|cell| cell.set(value));
}

const repeater_output_code: [u8; 4] = [2, 3, 0, 1];

const click_on_pitch: f32 = 0.6;
const click_off_pitch: f32 = 0.5;

/// The read-only surface the original's `anytype` world maps provide.
pub trait WorldView {
    fn get_block(&self, pos: BlockPos) -> Block;
    fn get_block_metadata(&self, pos: BlockPos) -> u8;
}

pub fn can_provide_power(id: Block) -> bool {
    match id {
        Block::RedstoneWire => wires_provide_power(),
        Block::Lever | Block::Button | Block::PressurePlateStone | Block::PressurePlatePlanks => true,
        Block::RailDetector => true,
        Block::TorchRedstoneOff | Block::TorchRedstoneOn => true,
        _ => false,
    }
}

fn is_power_provider_or_wire(world_map: &impl WorldView, pos: BlockPos, code: Option<u8>) -> bool {
    let id = world_map.get_block(pos);
    if id == Block::RedstoneWire {
        return true;
    }
    if id == Block::Air {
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
    want == repeater_output_code[block::repeater_facing(world_map.get_block_metadata(pos)) as usize]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireConnections {
    pub west: bool,
    pub east: bool,
    pub north: bool,
    pub south: bool,
}

pub fn wire_connections(world_map: &impl WorldView, pos: BlockPos) -> WireConnections {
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
    match world_map.get_block(pos) {
        Block::RedstoneWire => wire_powering_to(world_map, pos, side),
        Block::TorchRedstoneOn => torch_powering_to(metadata, side),
        Block::Lever | Block::Button => block::is_powered(metadata),
        Block::RailDetector => metadata & block::rail_flag_bit != 0,
        Block::PressurePlateStone | Block::PressurePlatePlanks => metadata > 0,
        Block::RepeaterOn => repeater_powering_to(metadata, side),
        _ => false,
    }
}

pub fn is_indirectly_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    match world_map.get_block(pos) {
        Block::RedstoneWire => wires_provide_power() && wire_powering_to(world_map, pos, side),
        Block::TorchRedstoneOn | Block::TorchRedstoneOff => {
            side == Side::Down && is_powering_to(world_map, pos, side)
        }
        Block::RailDetector => metadata & block::rail_flag_bit != 0 && side == Side::Up,
        Block::Lever => switch_indirectly_powering_to(metadata, side, true),
        Block::Button => switch_indirectly_powering_to(metadata, side, false),
        Block::PressurePlateStone | Block::PressurePlatePlanks => metadata != 0 && side == Side::Up,
        Block::RepeaterOn => repeater_powering_to(metadata, side),
        _ => false,
    }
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

fn max_current_strength(world_map: &World, pos: BlockPos, current: i32) -> i32 {
    if world_map.get_block(pos) != Block::RedstoneWire {
        return current;
    }
    let strength: i32 = i32::from(world_map.get_block_metadata(pos));
    strength.max(current)
}

fn side_step(index: usize, x: i32, z: i32) -> [i32; 2] {
    match index {
        0 => [x - 1, z],
        1 => [x + 1, z],
        2 => [x, z - 1],
        _ => [x, z + 1],
    }
}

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
            .notify_blocks_of_neighbor_change(wire, Block::RedstoneWire);
    }
}

fn notify_wire_neighbors(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::RedstoneWire {
        return;
    }
    world_map.notify_blocks_of_neighbor_change(pos, Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(-1, 0, 0), Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(1, 0, 0), Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, -1), Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, 1), Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::RedstoneWire);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::RedstoneWire);
}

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

fn notify_around(world_map: &mut World, pos: BlockPos, id: Block) {
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(-1, 0, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(1, 0, 0), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, -1), id);
    world_map.notify_blocks_of_neighbor_change(pos.offset(0, 0, 1), id);
}

fn torch_support_powered(world_map: &World, pos: BlockPos) -> bool {
    match world_map.get_block_metadata(pos) {
        5 => is_block_indirectly_providing_power_to(world_map, pos.offset(0, -1, 0), Side::Down),
        3 => is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, -1), Side::North),
        4 => is_block_indirectly_providing_power_to(world_map, pos.offset(0, 0, 1), Side::South),
        1 => is_block_indirectly_providing_power_to(world_map, pos.offset(-1, 0, 0), Side::West),
        2 => is_block_indirectly_providing_power_to(world_map, pos.offset(1, 0, 0), Side::East),
        _ => false,
    }
}

pub const burnout_window: i64 = 100;
pub const burnout_limit: usize = 8;

fn check_for_burnout(world_map: &mut World, pos: BlockPos, record: bool) -> bool {
    if record {
        world_map.torch_updates.push(world::TorchUpdate {
            pos,
            time: world_map.time,
        });
    }

    let mut seen: usize = 0;
    for entry in &world_map.torch_updates {
        if entry.pos != pos {
            continue;
        }
        seen += 1;
        if seen >= burnout_limit {
            return true;
        }
    }
    false
}

fn torch_tick(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    let suppressed = torch_support_powered(world_map, pos);

    while !world_map.torch_updates.is_empty()
        && world_map.time - world_map.torch_updates[0].time > burnout_window
    {
        world_map.torch_updates.remove(0);
    }

    if id == Block::TorchRedstoneOn {
        if !suppressed {
            return;
        }
        let metadata = world_map.get_block_metadata(pos);
        world_map.set_block_and_metadata_with_notify(pos, Block::TorchRedstoneOff, metadata);
        if check_for_burnout(world_map, pos, true) {
            world_map.play_fizz_at(pos);
            world_map.burnt_out.push(pos);
        }
        return;
    }

    if suppressed {
        return;
    }
    if check_for_burnout(world_map, pos, false) {
        return;
    }
    let metadata = world_map.get_block_metadata(pos);
    world_map.set_block_and_metadata_with_notify(pos, Block::TorchRedstoneOn, metadata);
}

fn repeater_input_powered(world_map: &World, pos: BlockPos, metadata: u8) -> bool {
    let facing = block::repeater_facing(metadata);
    let source: [i32; 3] = match facing {
        0 => [pos.x, pos.y, pos.z + 1],
        1 => [pos.x - 1, pos.y, pos.z],
        2 => [pos.x, pos.y, pos.z - 1],
        _ => [pos.x + 1, pos.y, pos.z],
    };
    let side: Side = match facing {
        0 => Side::South,
        1 => Side::West,
        2 => Side::North,
        _ => Side::East,
    };

    if is_block_indirectly_providing_power_to(
        world_map,
        BlockPos::new(source[0], source[1], source[2]),
        side,
    ) {
        return true;
    }
    world_map.get_block(BlockPos::new(source[0], source[1], source[2])) == Block::RedstoneWire
        && world_map.get_block_metadata(BlockPos::new(source[0], source[1], source[2])) > 0
}

fn repeater_tick(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    let powered = repeater_input_powered(world_map, pos, metadata);

    if id == Block::RepeaterOn && !powered {
        world_map.set_block_and_metadata_with_notify(pos, Block::RepeaterOff, metadata);
        return;
    }
    if id == Block::RepeaterOn {
        return;
    }

    world_map.set_block_and_metadata_with_notify(pos, Block::RepeaterOn, metadata);
    if !powered {
        world_map.schedule_block_update(pos, Block::RepeaterOn, block::repeater_tick_rate(metadata));
    }
}

fn plate_probe_box(pos: BlockPos) -> Aabb {
    let margin: f64 = 2.0 / 16.0;
    let fx: f64 = f64::from(pos.x);
    let fy: f64 = f64::from(pos.y);
    let fz: f64 = f64::from(pos.z);
    Aabb::new(
        fx + margin,
        fy,
        fz + margin,
        fx + 1.0 - margin,
        fy + 0.25,
        fz + 1.0 - margin,
    )
}

fn plate_occupied(world_map: &World, pos: BlockPos) -> bool {
    let Some(probe) = world_map.entity_probe.as_ref() else {
        return false;
    };
    let box_ = plate_probe_box(pos);
    let living_only = world_map.get_block(pos) == Block::PressurePlateStone;
    probe.borrow_mut().any_in_box(box_, living_only)
}

fn plate_settle(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    let was_pressed = world_map.get_block_metadata(pos) == 1;
    let pressed = plate_occupied(world_map, pos);

    if pressed != was_pressed {
        world_map.set_block_metadata_with_notify(pos, if pressed { 1 } else { 0 });
        world_map.notify_blocks_of_neighbor_change(pos, id);
        world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
        world_map.play_switch_click(
            pos,
            0.1,
            if pressed { click_on_pitch } else { click_off_pitch },
        );
    }

    if pressed {
        world_map.schedule_block_update(pos, id, id.tick_rate());
    }
}

fn door_power_change(world_map: &mut World, pos: BlockPos, powered: bool) {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    if block::door_is_top(metadata) {
        if world_map.get_block(pos.offset(0, -1, 0)) == id {
            door_power_change(world_map, pos.offset(0, -1, 0), powered);
        }
        return;
    }
    if block::door_is_open(metadata) == powered {
        return;
    }
    block_update::toggle_door(world_map, pos);
}

fn rail_is_powered(world_map: &World, pos: BlockPos) -> bool {
    is_block_indirectly_getting_powered(world_map, pos)
        || is_block_indirectly_getting_powered(world_map, pos.offset(0, 1, 0))
}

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
    let mut shape = metadata & block::rail_shape_mask;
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
    level && powered_rail_link(world_map, BlockPos::new(cx, cy - 1, cz), ahead, depth, shape)
}

fn powered_rail_link(world_map: &World, pos: BlockPos, ahead: bool, depth: u8, axis: u8) -> bool {
    if world_map.get_block(pos) != Block::RailPowered {
        return false;
    }

    let metadata = world_map.get_block_metadata(pos);
    let shape = metadata & block::rail_shape_mask;
    if axis == 1 && (shape == 0 || shape == 4 || shape == 5) {
        return false;
    }
    if axis == 0 && (shape == 1 || shape == 2 || shape == 3) {
        return false;
    }

    if metadata & block::rail_flag_bit == 0 {
        return false;
    }
    if rail_is_powered(world_map, pos) {
        return true;
    }
    powered_rail_chain(world_map, pos, metadata, ahead, depth + 1)
}

fn rail_neighbor_change(world_map: &mut World, pos: BlockPos, id: Block, source: Block) {
    if !rail::can_stay(world_map, pos) {
        return;
    }

    if id == Block::RailPowered {
        let metadata = world_map.get_block_metadata(pos);
        let shape = metadata & block::rail_shape_mask;
        let live = rail_is_powered(world_map, pos)
            || powered_rail_chain(world_map, pos, metadata, true, 0)
            || powered_rail_chain(world_map, pos, metadata, false, 0);

        let mut changed = false;
        if live && metadata & block::rail_flag_bit == 0 {
            world_map.set_block_metadata_with_notify(pos, shape | block::rail_flag_bit);
            changed = true;
        } else if !live && metadata & block::rail_flag_bit != 0 {
            world_map.set_block_metadata_with_notify(pos, shape);
            changed = true;
        }

        if changed {
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
            if block::rail_is_sloped(shape) {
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
    if logic.adjacent_tracks() != 3 {
        return;
    }
    rail::refresh_at(world_map, pos, false);
}

fn dispenser_is_powered(world_map: &World, pos: BlockPos) -> bool {
    is_block_indirectly_getting_powered(world_map, pos)
        || is_block_indirectly_getting_powered(world_map, pos.offset(0, 1, 0))
}

fn trapdoor_power_change(world_map: &mut World, pos: BlockPos, powered: bool) {
    if block::trapdoor_is_open(world_map.get_block_metadata(pos)) == powered {
        return;
    }
    block_update::toggle_trapdoor(world_map, pos);
}

pub fn on_block_added(world_map: &mut World, pos: BlockPos, id: Block) {
    match id {
        Block::RedstoneWire => {
            update_and_propagate_current_strength(world_map, pos);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::RedstoneWire);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::RedstoneWire);
            notify_wire_ring(world_map, pos);
        }
        Block::TorchRedstoneOn => notify_around(world_map, pos, id),
        Block::RepeaterOff | Block::RepeaterOn => notify_around(world_map, pos, id),
        Block::Piston | Block::PistonSticky => piston::on_block_added(world_map, pos),
        _ => {}
    }
}

pub fn on_block_removed(world_map: &mut World, pos: BlockPos, id: Block, metadata: u8) {
    match id {
        Block::RedstoneWire => {
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::RedstoneWire);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::RedstoneWire);
            update_and_propagate_current_strength(world_map, pos);
            notify_wire_ring(world_map, pos);
        }
        Block::TorchRedstoneOn => notify_around(world_map, pos, id),
        Block::Lever | Block::Button => {
            if !block::is_powered(metadata) {
                return;
            }
            notify_attachment(world_map, pos, id, metadata & block::facing_mask);
        }
        Block::PressurePlateStone | Block::PressurePlatePlanks => {
            if metadata == 0 {
                return;
            }
            world_map.notify_blocks_of_neighbor_change(pos, id);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
        }
        Block::PistonHead => piston::on_head_removed(world_map, pos, metadata),
        _ => {}
    }
}

pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos, source: Block) {
    let id = world_map.get_block(pos);
    match id {
        Block::RedstoneWire => update_and_propagate_current_strength(world_map, pos),
        Block::TorchRedstoneOff | Block::TorchRedstoneOn => {
            world_map.schedule_block_update(pos, id, id.tick_rate());
        }
        Block::RepeaterOff | Block::RepeaterOn => {
            let metadata = world_map.get_block_metadata(pos);
            let powered = repeater_input_powered(world_map, pos, metadata);
            if (id == Block::RepeaterOn) != powered {
                world_map.schedule_block_update(pos, id, block::repeater_tick_rate(metadata));
            }
        }
        Block::DoorWood | Block::DoorIron => {
            if !can_provide_power(source) {
                return;
            }
            let metadata = world_map.get_block_metadata(pos);
            if block::door_is_top(metadata) {
                if world_map.get_block(pos.offset(0, -1, 0)) == id {
                    on_neighbor_change(world_map, pos.offset(0, -1, 0), source);
                }
                return;
            }
            let powered = is_block_indirectly_getting_powered(world_map, pos)
                || is_block_indirectly_getting_powered(world_map, pos.offset(0, 1, 0));
            door_power_change(world_map, pos, powered);
        }
        Block::Trapdoor => {
            if !can_provide_power(source) {
                return;
            }
            let powered = is_block_indirectly_getting_powered(world_map, pos);
            trapdoor_power_change(world_map, pos, powered);
        }
        Block::Dispenser => {
            if !can_provide_power(source) {
                return;
            }
            if !dispenser_is_powered(world_map, pos) {
                return;
            }
            world_map.schedule_block_update(pos, id, id.tick_rate());
        }
        Block::NoteBlock => {
            if !can_provide_power(source) {
                return;
            }
            let powered = is_block_getting_powered(world_map, pos);
            note::on_power_change(world_map, pos, powered);
        }
        Block::Rail | Block::RailPowered | Block::RailDetector => {
            rail_neighbor_change(world_map, pos, id, source);
        }
        Block::Piston | Block::PistonSticky => piston::on_neighbor_change(world_map, pos),
        Block::PistonHead => piston::on_head_neighbor_change(world_map, pos),
        _ => {}
    }
}

pub fn handles_tick(id: Block) -> bool {
    matches!(
        id,
        Block::TorchRedstoneOff
            | Block::TorchRedstoneOn
            | Block::RepeaterOff
            | Block::RepeaterOn
            | Block::Button
            | Block::PressurePlateStone
            | Block::PressurePlatePlanks
            | Block::OreRedstoneGlowing
            | Block::Dispenser
            | Block::RailDetector
    )
}

pub fn tick(world_map: &mut World, pos: BlockPos, id: Block) {
    match id {
        Block::TorchRedstoneOff | Block::TorchRedstoneOn => torch_tick(world_map, pos),
        Block::RepeaterOff | Block::RepeaterOn => repeater_tick(world_map, pos),
        Block::Button => {
            let metadata = world_map.get_block_metadata(pos);
            if !block::is_powered(metadata) {
                return;
            }
            let facing = metadata & block::facing_mask;
            world_map.set_block_metadata_with_notify(pos, facing);
            notify_attachment(world_map, pos, id, facing);
            world_map.play_switch_click(pos, 0.5, click_off_pitch);
        }
        Block::PressurePlateStone | Block::PressurePlatePlanks => {
            if world_map.get_block_metadata(pos) == 0 {
                return;
            }
            plate_settle(world_map, pos);
        }
        Block::OreRedstoneGlowing => world_map.set_block_with_notify(pos, Block::OreRedstone),
        Block::Dispenser => {
            if dispenser_is_powered(world_map, pos) {
                world_map.dispense(pos);
            }
        }
        Block::RailDetector => {
            if world_map.get_block_metadata(pos) & block::rail_flag_bit == 0 {
                return;
            }
            let occupied = detector_occupied(world_map, pos);
            set_detector_rail(world_map, pos, occupied);
        }
        _ => {}
    }
}

const detector_inset: f64 = 2.0 / 16.0;
const detector_height: f64 = 0.25;

pub fn detector_box(pos: BlockPos) -> Aabb {
    let fx: f64 = f64::from(pos.x);
    let fy: f64 = f64::from(pos.y);
    let fz: f64 = f64::from(pos.z);
    Aabb::new(
        fx + detector_inset,
        fy,
        fz + detector_inset,
        fx + 1.0 - detector_inset,
        fy + detector_height,
        fz + 1.0 - detector_inset,
    )
}

pub fn on_minecart_over_rail(world_map: &mut World, cart: Aabb) {
    let min_x = floor_double(cart.min_x);
    let max_x = floor_double(cart.max_x);
    let min_y = floor_double(cart.min_y);
    let max_y = floor_double(cart.max_y);
    let min_z = floor_double(cart.min_z);
    let max_z = floor_double(cart.max_z);
    for x in min_x..=max_x {
        for y in min_y..=max_y {
            for z in min_z..=max_z {
                let pos = BlockPos::new(x, y, z);
                if world_map.get_block(pos) != Block::RailDetector {
                    continue;
                }
                if !detector_box(pos).intersects(cart) {
                    continue;
                }
                set_detector_rail(world_map, pos, true);
            }
        }
    }
}

fn detector_occupied(world_map: &World, pos: BlockPos) -> bool {
    let Some(probe) = world_map.entity_probe.as_ref() else {
        return false;
    };
    let box_ = detector_box(pos);
    probe.borrow_mut().any_in_box(box_, false)
}

fn set_detector_rail(world_map: &mut World, pos: BlockPos, occupied: bool) {
    let metadata = world_map.get_block_metadata(pos);
    let live = metadata & block::rail_flag_bit != 0;

    if occupied && !live {
        world_map.set_block_metadata_with_notify(pos, metadata | block::rail_flag_bit);
        world_map.notify_blocks_of_neighbor_change(pos, Block::RailDetector);
        world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::RailDetector);
    }

    if !occupied && live {
        world_map.set_block_metadata_with_notify(pos, metadata & block::rail_shape_mask);
        world_map.notify_blocks_of_neighbor_change(pos, Block::RailDetector);
        world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::RailDetector);
    }

    if occupied {
        world_map.schedule_block_update(pos, Block::RailDetector, Block::RailDetector.tick_rate());
    }
}

pub fn on_entity_collided(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    if id != Block::PressurePlateStone && id != Block::PressurePlatePlanks {
        return;
    }
    if world_map.get_block_metadata(pos) == 1 {
        return;
    }
    plate_settle(world_map, pos);
}

pub fn light_redstone_ore(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::OreRedstone {
        return;
    }
    world_map.set_block_with_notify(pos, Block::OreRedstoneGlowing);
}

pub fn activate(world_map: &mut World, pos: BlockPos) -> bool {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    match id {
        Block::Lever => {
            let facing = metadata & block::facing_mask;
            let flipped = block::power_bit - (metadata & block::power_bit);
            world_map.set_block_metadata_with_notify(pos, facing + flipped);
            world_map.play_switch_click(
                pos,
                0.5,
                if flipped > 0 {
                    click_on_pitch
                } else {
                    click_off_pitch
                },
            );
            notify_attachment(world_map, pos, id, facing);
            true
        }
        Block::Button => {
            if block::is_powered(metadata) {
                return true;
            }
            let facing = metadata & block::facing_mask;
            world_map.set_block_metadata_with_notify(pos, facing + block::power_bit);
            world_map.play_switch_click(pos, 0.5, click_on_pitch);
            notify_attachment(world_map, pos, id, facing);
            world_map.schedule_block_update(pos, id, id.tick_rate());
            true
        }
        Block::RepeaterOff | Block::RepeaterOn => {
            let delay = (((u32::from(block::repeater_delay(metadata)) + 1) << 2) & 12) as u8;
            world_map.set_block_metadata_with_notify(pos, delay | (metadata & 3));
            true
        }
        _ => false,
    }
}

pub fn on_block_placed(world_map: &mut World, pos: BlockPos, id: Block, player: Vec3, yaw: f32) {
    if id.is_piston_base() {
        piston::on_block_placed(world_map, pos, player, yaw);
        return;
    }
    if !id.is_repeater() {
        return;
    }
    let facing = block::repeater_facing_from_yaw(yaw);
    world_map.set_block_metadata_with_notify(pos, facing);
    if repeater_input_powered(world_map, pos, facing) {
        world_map.schedule_block_update(pos, id, 1);
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB shims
//
// Each module below stands in for a subsystem that is not ported yet. Only the
// items redstone.zig actually uses are provided, and their behavior is copied
// from the real Zig source where the redstone tests depend on it.
// ---------------------------------------------------------------------------

// PORT-STUB: minimal slice of `src/world/block.zig`. Holds the block ids,
// metadata bit helpers, material/shape classification and the small pure
// helpers redstone.zig touches. Unrelated block behavior is omitted.
pub mod block {
    #[repr(u8)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Block {
        Air,
        Stone,
        Cobblestone,
        Dispenser,
        NoteBlock,
        RailPowered,
        RailDetector,
        PistonSticky,
        Piston,
        PistonHead,
        RedstoneWire,
        DoorWood,
        Rail,
        Lever,
        PressurePlateStone,
        DoorIron,
        PressurePlatePlanks,
        OreRedstone,
        OreRedstoneGlowing,
        TorchRedstoneOff,
        TorchRedstoneOn,
        Button,
        RepeaterOff,
        RepeaterOn,
        Trapdoor,
    }

    #[repr(u8)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Side {
        Down,
        Up,
        North,
        South,
        West,
        East,
    }

    impl Side {
        pub fn step(self) -> [i32; 3] {
            match self {
                Side::Down => [0, -1, 0],
                Side::Up => [0, 1, 0],
                Side::North => [0, 0, -1],
                Side::South => [0, 0, 1],
                Side::West => [-1, 0, 0],
                Side::East => [1, 0, 0],
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Material {
        Air,
        Rock,
        Iron,
        Wood,
        Circuits,
        Piston,
    }

    impl Material {
        pub fn blocks_grass(self) -> bool {
            !matches!(self, Material::Air | Material::Circuits)
        }

        pub fn is_liquid(self) -> bool {
            false
        }

        pub fn builds_normal_cube(self) -> bool {
            !matches!(self, Material::Air | Material::Circuits)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Shape {
        Cube,
        Torch,
        Wire,
        Lever,
        Button,
        Plate,
        Repeater,
        Door,
        Trapdoor,
        Rail,
        Piston,
        PistonHead,
    }

    impl Block {
        pub fn material(self) -> Material {
            match self {
                Block::Air => Material::Air,
                Block::Stone
                | Block::Cobblestone
                | Block::Dispenser
                | Block::OreRedstone
                | Block::OreRedstoneGlowing
                | Block::PressurePlateStone => Material::Rock,
                Block::DoorIron => Material::Iron,
                Block::NoteBlock
                | Block::DoorWood
                | Block::Trapdoor
                | Block::PressurePlatePlanks => Material::Wood,
                Block::TorchRedstoneOff
                | Block::TorchRedstoneOn
                | Block::RedstoneWire
                | Block::Lever
                | Block::Button
                | Block::RepeaterOff
                | Block::RepeaterOn
                | Block::Rail
                | Block::RailPowered
                | Block::RailDetector => Material::Circuits,
                Block::Piston | Block::PistonSticky | Block::PistonHead => Material::Piston,
            }
        }

        pub fn shape(self) -> Shape {
            match self {
                Block::TorchRedstoneOff | Block::TorchRedstoneOn => Shape::Torch,
                Block::RedstoneWire => Shape::Wire,
                Block::Rail | Block::RailPowered | Block::RailDetector => Shape::Rail,
                Block::Lever => Shape::Lever,
                Block::Button => Shape::Button,
                Block::PressurePlateStone | Block::PressurePlatePlanks => Shape::Plate,
                Block::RepeaterOff | Block::RepeaterOn => Shape::Repeater,
                Block::DoorWood | Block::DoorIron => Shape::Door,
                Block::Trapdoor => Shape::Trapdoor,
                Block::Piston | Block::PistonSticky => Shape::Piston,
                Block::PistonHead => Shape::PistonHead,
                _ => Shape::Cube,
            }
        }

        pub fn is_normal_cube(self) -> bool {
            if !self.material().builds_normal_cube() {
                return false;
            }
            self.shape() == Shape::Cube
        }

        pub fn is_opaque_cube(self) -> bool {
            match self {
                Block::DoorWood
                | Block::DoorIron
                | Block::Trapdoor
                | Block::PressurePlateStone
                | Block::PressurePlatePlanks
                | Block::Piston
                | Block::PistonSticky
                | Block::PistonHead => false,
                _ => self.material().blocks_grass() && !self.material().is_liquid(),
            }
        }

        pub fn is_replaceable(self) -> bool {
            self == Block::Air
        }

        pub fn tick_rate(self) -> u32 {
            match self {
                Block::TorchRedstoneOff | Block::TorchRedstoneOn => 2,
                Block::Dispenser => 4,
                Block::RailDetector => 20,
                Block::Button | Block::PressurePlateStone | Block::PressurePlatePlanks => 20,
                Block::OreRedstoneGlowing => 30,
                _ => 0,
            }
        }

        pub fn is_repeater(self) -> bool {
            matches!(self, Block::RepeaterOff | Block::RepeaterOn)
        }

        pub fn is_piston_base(self) -> bool {
            matches!(self, Block::Piston | Block::PistonSticky)
        }
    }

    pub const power_bit: u8 = 8;
    pub const facing_mask: u8 = 7;
    pub const rail_flag_bit: u8 = 8;
    pub const rail_shape_mask: u8 = 7;
    pub const door_open_bit: u8 = 4;
    pub const door_top_bit: u8 = 8;
    pub const trapdoor_open_bit: u8 = 4;

    pub fn is_powered(metadata: u8) -> bool {
        metadata & power_bit != 0
    }

    pub fn repeater_facing(metadata: u8) -> u8 {
        metadata & 3
    }

    pub fn repeater_delay(metadata: u8) -> u8 {
        (metadata & 12) >> 2
    }

    pub fn repeater_tick_rate(metadata: u8) -> u32 {
        (u32::from(repeater_delay(metadata)) + 1) * 2
    }

    pub fn repeater_facing_from_yaw(yaw: f32) -> u8 {
        let quarter = ((yaw as f64) * 4.0 / 360.0 + 0.5).floor();
        let wrapped = quarter.rem_euclid(4.0) as u8;
        (wrapped + 2) % 4
    }

    pub fn rail_shape(id: Block, metadata: u8) -> u8 {
        if matches!(id, Block::RailPowered | Block::RailDetector) {
            metadata & rail_shape_mask
        } else {
            metadata
        }
    }

    pub fn rail_is_sloped(shape: u8) -> bool {
        (2..=5).contains(&shape)
    }

    pub fn door_is_top(metadata: u8) -> bool {
        metadata & door_top_bit != 0
    }

    pub fn door_is_open(metadata: u8) -> bool {
        metadata & door_open_bit != 0
    }

    pub fn door_facing_from_yaw(yaw: f32) -> u8 {
        let quarter = ((yaw.rem_euclid(360.0) + 180.0) * 4.0 / 360.0 - 0.5).floor();
        (quarter as i32).rem_euclid(4) as u8
    }

    pub fn door_hinge_step(facing: u8) -> [i32; 2] {
        match facing {
            0 => [0, 1],
            1 => [-1, 0],
            2 => [0, -1],
            _ => [1, 0],
        }
    }

    pub fn trapdoor_is_open(metadata: u8) -> bool {
        metadata & trapdoor_open_bit != 0
    }

    pub fn trapdoor_support_step(metadata: u8) -> [i32; 3] {
        match metadata & 3 {
            0 => [0, 0, 1],
            1 => [0, 0, -1],
            2 => [1, 0, 0],
            _ => [-1, 0, 0],
        }
    }

    pub fn dispenser_step(metadata: u8) -> [i32; 2] {
        match metadata {
            3 => [0, 1],
            2 => [0, -1],
            5 => [1, 0],
            _ => [-1, 0],
        }
    }
}

// Adapter over the generated `rosebed-assets` registry, the Rust home of the
// `assets` module the Zig build wrote to `src/assets/root.zig`. It re-exports
// the real `Sound { key, variants }` and the sound handles redstone.zig plays,
// so call sites keep using `assets::sounds::random::{click, fizz}` and
// `assets::Sound`.
pub mod assets {
    pub use rosebed_assets::{Asset, Sound};

    pub mod sounds {
        pub mod random {
            pub use rosebed_assets::sounds::random::{click, fizz};
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn sound_handles_come_from_the_generated_registry() {
            assert_eq!(
                rosebed_assets::sounds::random::click.key,
                sounds::random::click.key
            );
            assert_eq!(
                rosebed_assets::sounds::random::fizz.key,
                sounds::random::fizz.key
            );
        }
    }
}

// PORT-STUB: minimal slice of `src/world/Chunk.zig`: a 16x128x16 block and
// metadata store with the original block index layout.
pub mod chunk {
    use super::block::Block;

    pub const width: usize = 16;
    pub const height: usize = 128;
    pub const volume: usize = width * height * width;

    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Vec<Block>,
        metadata: Vec<u8>,
    }

    impl Chunk {
        pub fn new(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: vec![Block::Air; volume],
                metadata: vec![0; volume],
            }
        }

        fn block_index(x: usize, y: usize, z: usize) -> usize {
            (x << 11) | (z << 7) | y
        }

        pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
            self.blocks[Chunk::block_index(x, y, z)]
        }

        pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: Block) {
            self.blocks[Chunk::block_index(x, y, z)] = id;
        }

        pub fn get_block_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
            self.metadata[Chunk::block_index(x, y, z)]
        }

        pub fn set_block_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
            self.metadata[Chunk::block_index(x, y, z)] = value & 0xF;
        }
    }
}

// PORT-STUB: minimal slice of `src/world/World.zig` (plus `dispenser.zig` and
// `item.zig` types it exposes). Chunk lookup, block/metadata access, the
// notify/schedule/tick loop and the dispenser tile entity are ported from the
// real source; render/light/save/entity systems are omitted.
pub mod world {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::collections::HashSet;
    use std::rc::Rc;

    use rosebed_core::math::Aabb;
    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_core::world::java_random::JavaRandom;

    use super::block;
    use super::block::Block;
    use super::block::Side;
    use super::chunk;
    use super::chunk::Chunk;
    use super::WorldView;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Item {
        Arrow,
        Egg,
        Snowball,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    impl Id {
        pub fn block(id: Block) -> Id {
            Id::Block(id)
        }

        pub fn item(id: Item) -> Id {
            Id::Item(id)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }

    pub const slot_count: usize = 9;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Dispenser {
        pub items: [Option<Stack>; slot_count],
    }

    impl Default for Dispenser {
        fn default() -> Dispenser {
            Dispenser {
                items: [None; slot_count],
            }
        }
    }

    impl Dispenser {
        pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
            &mut self.items[index]
        }

        pub fn is_empty(&self) -> bool {
            self.items.iter().all(|maybe_stack| maybe_stack.is_none())
        }

        pub fn take_random_stack(&mut self, rand: &mut JavaRandom) -> Option<Stack> {
            let mut chosen: Option<usize> = None;
            let mut seen: i32 = 1;

            for index in 0..slot_count {
                if self.items[index].is_none() {
                    continue;
                }
                let roll = rand.next_int_bound(seen);
                seen += 1;
                if roll == 0 {
                    chosen = Some(index);
                }
            }

            let index = chosen?;
            let held = &mut self.items[index];
            let mut one = held.unwrap();
            one.count = 1;
            if held.unwrap().count <= 1 {
                *held = None;
            } else {
                held.as_mut().unwrap().count -= 1;
            }
            Some(one)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Dispensed {
        pub pos: BlockPos,
        pub step: [i32; 2],
        pub stack: Stack,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TorchUpdate {
        pub pos: BlockPos,
        pub time: i64,
    }

    #[repr(i32)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum AuxSfx {
        DispenserDispense = 1000,
        DispenserFail = 1001,
        DispenserLaunch = 1002,
        DoorToggle = 1003,
        Fizz = 1004,
        RecordPlay = 1005,
        DispenserSmoke = 2000,
        BlockBreak = 2001,
    }

    pub trait EntityProbe {
        fn any_in_box(&mut self, box_: Aabb, living_only: bool) -> bool;
    }

    pub trait SoundSink {
        fn play_sound(&mut self, sound: super::assets::Sound, at: Vec3, volume: f32, pitch: f32);
        fn play_record(&mut self, name: Option<&str>, pos: BlockPos);
    }

    pub trait AuxSfxSink {
        fn play(&mut self, effect: AuxSfx, pos: BlockPos, data: i32);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct ScheduledTick {
        pos: BlockPos,
        id: Block,
        time: i64,
    }

    const load_radius: i32 = 8;
    pub const max_ticks_per_update: usize = 1000;

    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
        pub time: i64,
        pub burnt_out: Vec<BlockPos>,
        pub torch_updates: Vec<TorchUpdate>,
        scheduled: Vec<ScheduledTick>,
        scheduled_keys: HashSet<(BlockPos, Block)>,
        due: Vec<ScheduledTick>,
        pub entity_probe: Option<Rc<RefCell<dyn EntityProbe>>>,
        pub sound_sink: Option<Rc<RefCell<dyn SoundSink>>>,
        pub aux_sfx_sink: Option<Rc<RefCell<dyn AuxSfxSink>>>,
        pub editing_blocks: bool,
        pub scheduled_updates_are_immediate: bool,
        dispensers: HashMap<BlockPos, Dispenser>,
        pub dispensed: Vec<Dispensed>,
        pub rand: JavaRandom,
    }

    impl World {
        pub fn init() -> World {
            World {
                chunks: HashMap::new(),
                time: 0,
                burnt_out: Vec::new(),
                torch_updates: Vec::new(),
                scheduled: Vec::new(),
                scheduled_keys: HashSet::new(),
                due: Vec::new(),
                entity_probe: None,
                sound_sink: None,
                aux_sfx_sink: None,
                editing_blocks: false,
                scheduled_updates_are_immediate: false,
                dispensers: HashMap::new(),
                dispensed: Vec::new(),
                rand: JavaRandom::new(0),
            }
        }

        pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
            self.chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&(chunk_x, chunk_z))
        }

        fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            self.chunks.get_mut(&(chunk_x, chunk_z))
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return Block::Air;
            }
            let Some(c) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
                return Block::Air;
            };
            c.get_block(
                pos.x.rem_euclid(16) as usize,
                pos.y as usize,
                pos.z.rem_euclid(16) as usize,
            )
        }

        pub fn set_block(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return;
            }
            let Some(c) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
                return;
            };
            c.set_block(
                pos.x.rem_euclid(16) as usize,
                pos.y as usize,
                pos.z.rem_euclid(16) as usize,
                id,
            );
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return 0;
            }
            let Some(c) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
                return 0;
            };
            c.get_block_metadata(
                pos.x.rem_euclid(16) as usize,
                pos.y as usize,
                pos.z.rem_euclid(16) as usize,
            )
        }

        pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return;
            }
            let Some(c) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
                return;
            };
            c.set_block_metadata(
                pos.x.rem_euclid(16) as usize,
                pos.y as usize,
                pos.z.rem_euclid(16) as usize,
                value,
            );
        }

        pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
            self.set_block_and_metadata_with_notify(pos, id, 0);
        }

        pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return;
            }
            if self
                .get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16))
                .is_none()
            {
                return;
            }
            let local_x = pos.x.rem_euclid(16) as usize;
            let local_y = pos.y as usize;
            let local_z = pos.z.rem_euclid(16) as usize;

            let (previous, previous_meta) = {
                let c = self
                    .get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16))
                    .unwrap();
                let previous = c.get_block(local_x, local_y, local_z);
                let previous_meta = c.get_block_metadata(local_x, local_y, local_z);
                c.set_block(local_x, local_y, local_z, id);
                (previous, previous_meta)
            };
            if previous != id {
                super::on_block_removed(self, pos, previous, previous_meta);
            }
            self.set_block_metadata(pos, meta);
            // PORT-STUB: leaf_decay.onBlockRemoved omitted (leaf decay not ported).
            self.on_block_added(pos, id);
            self.notify_block_change(pos);
        }

        pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
            if pos.y < 0 || pos.y >= chunk::height as i32 {
                return;
            }
            if self
                .get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16))
                .is_none()
            {
                return;
            }
            self.set_block_metadata(pos, meta);
            self.notify_block_change(pos);
        }

        fn notify_block_change(&mut self, pos: BlockPos) {
            // PORT-STUB: World.markChanged (render-access bookkeeping) omitted.
            let id = self.get_block(pos);
            self.notify_blocks_of_neighbor_change(pos, id);
        }

        pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
            if self.editing_blocks {
                return;
            }
            self.on_neighbor_block_change(pos.offset(-1, 0, 0), source);
            self.on_neighbor_block_change(pos.offset(1, 0, 0), source);
            self.on_neighbor_block_change(pos.offset(0, -1, 0), source);
            self.on_neighbor_block_change(pos.offset(0, 1, 0), source);
            self.on_neighbor_block_change(pos.offset(0, 0, -1), source);
            self.on_neighbor_block_change(pos.offset(0, 0, 1), source);
        }

        fn on_neighbor_block_change(&mut self, pos: BlockPos, source: Block) {
            // PORT-STUB: liquid, falling-block and tnt neighbor hooks omitted.
            super::block_update::on_neighbor_change(self, pos);
            super::on_neighbor_change(self, pos, source);
        }

        fn on_block_added(&mut self, pos: BlockPos, id: Block) {
            // PORT-STUB: fire/portal, fluids, falling blocks, rails and tnt hooks omitted.
            if id == Block::Dispenser {
                let facing = self.dispenser_default_facing(pos);
                self.set_block_metadata_with_notify(pos, facing);
            }
            super::on_block_added(self, pos, id);
        }

        fn dispenser_default_facing(&self, pos: BlockPos) -> u8 {
            let north = self.get_block(pos.offset(0, 0, -1)).is_opaque_cube();
            let south = self.get_block(pos.offset(0, 0, 1)).is_opaque_cube();
            let west = self.get_block(pos.offset(-1, 0, 0)).is_opaque_cube();
            let east = self.get_block(pos.offset(1, 0, 0)).is_opaque_cube();

            let mut facing: u8 = Side::South as u8;
            if north && !south {
                facing = Side::South as u8;
            }
            if south && !north {
                facing = Side::North as u8;
            }
            if west && !east {
                facing = Side::East as u8;
            }
            if east && !west {
                facing = Side::West as u8;
            }
            facing
        }

        pub fn chunks_exist(
            &self,
            min_x: i32,
            min_y: i32,
            min_z: i32,
            max_x: i32,
            max_y: i32,
            max_z: i32,
        ) -> bool {
            if max_y < 0 || min_y >= chunk::height as i32 {
                return false;
            }
            let width = chunk::width as i32;
            let mut chunk_x = min_x.div_euclid(width);
            while chunk_x <= max_x.div_euclid(width) {
                let mut chunk_z = min_z.div_euclid(width);
                while chunk_z <= max_z.div_euclid(width) {
                    if self.get_chunk(chunk_x, chunk_z).is_none() {
                        return false;
                    }
                    chunk_z += 1;
                }
                chunk_x += 1;
            }
            true
        }

        pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
            if !self.chunks_exist(
                pos.x - load_radius,
                pos.y - load_radius,
                pos.z - load_radius,
                pos.x + load_radius,
                pos.y + load_radius,
                pos.z + load_radius,
            ) {
                return;
            }

            if self.scheduled_updates_are_immediate {
                if self.get_block(pos) != id {
                    return;
                }
                if super::handles_tick(id) {
                    super::tick(self, pos, id);
                }
                return;
            }

            let entry = ScheduledTick {
                pos,
                id,
                time: self.time + i64::from(delay),
            };
            if !self.scheduled_keys.insert((pos, id)) {
                return;
            }
            self.scheduled.push(entry);
        }

        pub fn tick_updates(&mut self) {
            self.scheduled.sort_unstable_by_key(|entry| entry.time);

            let mut count: usize = 0;
            while count < self.scheduled.len()
                && count < max_ticks_per_update
                && self.scheduled[count].time <= self.time
            {
                count += 1;
            }
            if count == 0 {
                return;
            }

            self.due.clear();
            self.due.extend_from_slice(&self.scheduled[..count]);
            self.scheduled.drain(..count);
            for entry in &self.due {
                self.scheduled_keys.remove(&(entry.pos, entry.id));
            }

            let due = std::mem::take(&mut self.due);
            for entry in due {
                let pos = entry.pos;
                if !self.chunks_exist(
                    pos.x - load_radius,
                    pos.y - load_radius,
                    pos.z - load_radius,
                    pos.x + load_radius,
                    pos.y + load_radius,
                    pos.z + load_radius,
                ) {
                    continue;
                }
                if self.get_block(pos) != entry.id {
                    continue;
                }
                if super::handles_tick(entry.id) {
                    super::tick(self, pos, entry.id);
                }
            }
        }

        pub fn play_fizz_at(&mut self, pos: BlockPos) {
            let pitch = 2.6 + (self.rand.next_float() - self.rand.next_float()) * 0.8;
            self.play_sound_effect(
                pos.center(),
                super::assets::sounds::random::fizz,
                0.5,
                pitch,
            );
        }

        pub fn play_switch_click(&self, pos: BlockPos, y_offset: f64, pitch: f32) {
            let center = pos.center();
            self.play_sound_effect(
                Vec3::new(center.x, f64::from(pos.y) + y_offset, center.z),
                super::assets::sounds::random::click,
                0.3,
                pitch,
            );
        }

        pub fn play_sound_effect(
            &self,
            at: Vec3,
            sound: super::assets::Sound,
            volume: f32,
            pitch: f32,
        ) {
            let Some(sink) = self.sound_sink.as_ref() else {
                return;
            };
            sink.borrow_mut().play_sound(sound, at, volume, pitch);
        }

        pub fn play_record(&self, name: Option<&str>, pos: BlockPos) {
            let Some(sink) = self.sound_sink.as_ref() else {
                return;
            };
            sink.borrow_mut().play_record(name, pos);
        }

        pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
            let Some(sink) = self.aux_sfx_sink.as_ref() else {
                return;
            };
            sink.borrow_mut().play(effect, pos, data);
        }

        pub fn play_door_toggle(&self, pos: BlockPos) {
            self.play_aux_sfx(AuxSfx::DoorToggle, pos, 0);
        }

        pub fn dispenser_at(&mut self, pos: BlockPos) -> Option<&mut Dispenser> {
            self.dispensers.get_mut(&pos)
        }

        pub fn add_dispenser(&mut self, pos: BlockPos) -> &mut Dispenser {
            self.dispensers.entry(pos).or_default()
        }

        pub fn dispense(&mut self, pos: BlockPos) {
            let step = block::dispenser_step(self.get_block_metadata(pos));
            let taken = {
                let rand = &mut self.rand;
                match self.dispensers.get_mut(&pos) {
                    Some(state) => state.take_random_stack(rand),
                    None => return,
                }
            };
            let Some(stack) = taken else {
                self.play_aux_sfx(AuxSfx::DispenserFail, pos, 0);
                return;
            };
            self.play_aux_sfx(
                if launched_by_dispenser(stack) {
                    AuxSfx::DispenserLaunch
                } else {
                    AuxSfx::DispenserDispense
                },
                pos,
                0,
            );
            self.dispensed.push(Dispensed { pos, step, stack });
        }
    }

    pub fn launched_by_dispenser(stack: Stack) -> bool {
        match stack.id {
            Id::Item(id) => matches!(id, Item::Arrow | Item::Egg | Item::Snowball),
            Id::Block(_) => false,
        }
    }

    impl WorldView for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            World::get_block(self, pos)
        }

        fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            World::get_block_metadata(self, pos)
        }
    }
}

// PORT-STUB: minimal slice of `src/world/block_update.zig`: door/trapdoor
// toggling, door placement and the "pop off when unsupported" pass that the
// redstone tests exercise. Other block hooks (farmland, liquids, signs, beds,
// falling blocks) are omitted.
pub mod block_update {
    use rosebed_core::world::block_pos::BlockPos;

    use super::block;
    use super::block::Block;
    use super::chunk;
    use super::rail;
    use super::world::World;

    fn normal_cubes_beside(world_map: &World, pos: BlockPos) -> u8 {
        let mut count: u8 = 0;
        if world_map.get_block(pos).is_opaque_cube() {
            count += 1;
        }
        if world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
            count += 1;
        }
        count
    }

    fn door_beside(world_map: &World, pos: BlockPos, id: Block) -> bool {
        world_map.get_block(pos) == id || world_map.get_block(pos.offset(0, 1, 0)) == id
    }

    pub fn can_place_door_at(world_map: &World, pos: BlockPos) -> bool {
        if pos.y < 1 || pos.y + 1 >= chunk::height as i32 {
            return false;
        }
        if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
            return false;
        }
        world_map.get_block(pos).is_replaceable()
            && world_map.get_block(pos.offset(0, 1, 0)).is_replaceable()
    }

    pub fn place_door(world_map: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
        if !can_place_door_at(world_map, pos) {
            return false;
        }

        let facing = block::door_facing_from_yaw(yaw);
        let step = block::door_hinge_step(facing);
        let behind_x = pos.x - step[0];
        let behind_z = pos.z - step[1];
        let ahead_x = pos.x + step[0];
        let ahead_z = pos.z + step[1];

        let behind_solid = normal_cubes_beside(world_map, BlockPos::new(behind_x, pos.y, behind_z));
        let ahead_solid = normal_cubes_beside(world_map, BlockPos::new(ahead_x, pos.y, ahead_z));
        let behind_door = door_beside(world_map, BlockPos::new(behind_x, pos.y, behind_z), id);
        let ahead_door = door_beside(world_map, BlockPos::new(ahead_x, pos.y, ahead_z), id);

        let hinged_right = (behind_door && !ahead_door) || ahead_solid > behind_solid;
        let metadata: u8 = if hinged_right {
            (facing.wrapping_sub(1) & 3) + block::door_open_bit
        } else {
            facing
        };

        world_map.set_block_and_metadata_with_notify(pos, id, metadata);
        world_map.set_block_and_metadata_with_notify(
            pos.offset(0, 1, 0),
            id,
            metadata + block::door_top_bit,
        );
        true
    }

    pub fn toggle_door(world_map: &mut World, pos: BlockPos) {
        let id = world_map.get_block(pos);
        let metadata = world_map.get_block_metadata(pos);

        if block::door_is_top(metadata) {
            if world_map.get_block(pos.offset(0, -1, 0)) == id {
                toggle_door(world_map, pos.offset(0, -1, 0));
            }
            return;
        }

        if world_map.get_block(pos.offset(0, 1, 0)) == id {
            world_map.set_block_metadata_with_notify(
                pos.offset(0, 1, 0),
                (metadata ^ block::door_open_bit) + block::door_top_bit,
            );
        }
        world_map.set_block_metadata_with_notify(pos, metadata ^ block::door_open_bit);
        world_map.play_door_toggle(pos);
    }

    fn trapdoor_holds(world_map: &World, pos: BlockPos, metadata: u8) -> bool {
        let step = block::trapdoor_support_step(metadata);
        world_map
            .get_block(pos.offset(step[0], step[1], step[2]))
            .is_opaque_cube()
    }

    fn trapdoor_can_stay(world_map: &World, pos: BlockPos) -> bool {
        trapdoor_holds(world_map, pos, world_map.get_block_metadata(pos))
    }

    pub fn toggle_trapdoor(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        world_map.set_block_metadata_with_notify(pos, metadata ^ block::trapdoor_open_bit);
        world_map.play_door_toggle(pos);
    }

    fn torch_support(metadata: u8) -> Option<[i32; 3]> {
        match metadata {
            1 => Some([-1, 0, 0]),
            2 => Some([1, 0, 0]),
            3 => Some([0, 0, -1]),
            4 => Some([0, 0, 1]),
            5 => Some([0, -1, 0]),
            _ => None,
        }
    }

    fn torch_holds(world_map: &World, pos: BlockPos, metadata: u8) -> bool {
        let Some(offset) = torch_support(metadata) else {
            return false;
        };
        world_map
            .get_block(pos.offset(offset[0], offset[1], offset[2]))
            .is_opaque_cube()
    }

    fn torch_any_support(world_map: &World, pos: BlockPos) -> Option<u8> {
        for metadata in [1u8, 2, 3, 4, 5] {
            if torch_holds(world_map, pos, metadata) {
                return Some(metadata);
            }
        }
        None
    }

    fn torch_can_stay(world_map: &World, pos: BlockPos) -> bool {
        let metadata = world_map.get_block_metadata(pos);
        if torch_support(metadata).is_none() {
            return torch_any_support(world_map, pos).is_some();
        }
        torch_holds(world_map, pos, metadata)
    }

    fn door_can_stay(world_map: &World, pos: BlockPos, id: Block) -> bool {
        if block::door_is_top(world_map.get_block_metadata(pos)) {
            return world_map.get_block(pos.offset(0, -1, 0)) == id;
        }
        world_map.get_block(pos.offset(0, 1, 0)) == id
            && world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube()
    }

    fn lever_can_stay(world_map: &World, pos: BlockPos) -> bool {
        match world_map.get_block_metadata(pos) & block::facing_mask {
            1 => world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
            2 => world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
            3 => world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
            4 => world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
            _ => world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube(),
        }
    }

    fn lever_has_any_support(world_map: &World, pos: BlockPos) -> bool {
        world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
            || world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube()
            || world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube()
            || world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube()
            || world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
    }

    fn button_can_stay(world_map: &World, pos: BlockPos) -> bool {
        match world_map.get_block_metadata(pos) & block::facing_mask {
            1 => world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
            2 => world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
            3 => world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
            4 => world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
            _ => false,
        }
    }

    fn button_has_any_support(world_map: &World, pos: BlockPos) -> bool {
        world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
            || world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube()
            || world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube()
            || world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube()
    }

    pub fn can_stay_at(world_map: &World, pos: BlockPos, id: Block) -> bool {
        match id {
            Block::TorchRedstoneOff | Block::TorchRedstoneOn => torch_can_stay(world_map, pos),
            Block::RedstoneWire
            | Block::PressurePlateStone
            | Block::PressurePlatePlanks => {
                world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
            }
            Block::Rail | Block::RailPowered | Block::RailDetector => rail::can_stay(world_map, pos),
            Block::RepeaterOff | Block::RepeaterOn => {
                world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
            }
            Block::Lever => lever_can_stay(world_map, pos) && lever_has_any_support(world_map, pos),
            Block::Button => button_can_stay(world_map, pos) && button_has_any_support(world_map, pos),
            Block::DoorWood | Block::DoorIron => door_can_stay(world_map, pos, id),
            Block::Trapdoor => trapdoor_can_stay(world_map, pos),
            _ => true,
        }
    }

    fn pop_if_unsupported(world_map: &mut World, pos: BlockPos, id: Block) {
        if can_stay_at(world_map, pos, id) {
            return;
        }
        // PORT-STUB: item drops and sign removal omitted.
        world_map.set_block_with_notify(pos, Block::Air);
    }

    pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos) {
        let id = world_map.get_block(pos);
        // PORT-STUB: block-definition neighbor hooks (farmland) omitted.
        pop_if_unsupported(world_map, pos, id);
    }
}

// PORT-STUB: minimal slice of `src/world/rail.zig`. `can_stay` is copied from
// the original; `Logic`/`refresh_at` are inert stand-ins because redstone.zig
// only uses them for the (untested here) rail re-layout path.
pub mod rail {
    use rosebed_core::world::block_pos::BlockPos;

    use super::block;
    use super::world::World;

    pub fn can_stay(world_map: &World, pos: BlockPos) -> bool {
        let id = world_map.get_block(pos);
        if !world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube() {
            return false;
        }

        let shape = block::rail_shape(id, world_map.get_block_metadata(pos));
        match shape {
            2 => world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
            3 => world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
            4 => world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
            5 => world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
            _ => true,
        }
    }

    pub struct Logic {
        adjacent_tracks: u8,
    }

    impl Logic {
        // PORT-STUB: full track-layout scan omitted.
        pub fn at(_world_map: &mut World, _pos: BlockPos) -> Logic {
            Logic { adjacent_tracks: 0 }
        }

        pub fn adjacent_tracks(&self) -> u8 {
            self.adjacent_tracks
        }
    }

    // PORT-STUB: full rail re-layout omitted.
    pub fn refresh_at(_world_map: &mut World, _pos: BlockPos, _force: bool) {}
}

// PORT-STUB: piston hooks are inert stand-ins for `src/world/piston.zig`,
// which is not ported yet.
pub mod piston {
    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    use super::world::World;

    pub fn on_block_added(_world_map: &mut World, _pos: BlockPos) {}

    pub fn on_head_removed(_world_map: &mut World, _pos: BlockPos, _metadata: u8) {}

    pub fn on_neighbor_change(_world_map: &mut World, _pos: BlockPos) {}

    pub fn on_head_neighbor_change(_world_map: &mut World, _pos: BlockPos) {}

    pub fn on_block_placed(_world_map: &mut World, _pos: BlockPos, _player: Vec3, _yaw: f32) {}
}

// PORT-STUB: note-block power hook is an inert stand-in for
// `src/world/note.zig`, which is not ported yet.
pub mod note {
    use rosebed_core::world::block_pos::BlockPos;

    use super::world::World;

    pub fn on_power_change(_world_map: &mut World, _pos: BlockPos, _powered: bool) {}
}

// ---------------------------------------------------------------------------
// Tests (carried over from redstone.zig)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rosebed_core::math::Aabb;
    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    use super::activate;
    use super::assets;
    use super::block;
    use super::block::Block;
    use super::block::Side;
    use super::block_update;
    use super::chunk;
    use super::click_off_pitch;
    use super::click_on_pitch;
    use super::is_block_indirectly_getting_powered;
    use super::light_redstone_ore;
    use super::on_entity_collided;
    use super::world;
    use super::world::AuxSfx;
    use super::world::AuxSfxSink;
    use super::world::EntityProbe;
    use super::world::SoundSink;
    use super::world::World;

    fn flat_world(floor_height: u32) -> World {
        let mut w = World::init();

        let mut chunk_x: i32 = -1;
        while chunk_x <= 1 {
            let mut chunk_z: i32 = -1;
            while chunk_z <= 1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..chunk::width {
                    for z in 0..chunk::width {
                        let mut y: u32 = 0;
                        while y < floor_height {
                            chunk.set_block(x, y as usize, z, Block::Stone);
                            y += 1;
                        }
                    }
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        w
    }

    fn wire_world(dust: usize) -> World {
        let mut w = flat_world(12);

        for i in 0..dust {
            w.set_block_with_notify(
                BlockPos::new(8 + i as i32, 12, 8),
                Block::RedstoneWire,
            );
        }
        w
    }

    const floor_lever: u8 = 5 + block::power_bit;

    #[test]
    fn a_lever_powers_a_wire_run_and_the_signal_fades_one_level_per_block() {
        let mut w = wire_world(4);

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, floor_lever);

        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(14, w.get_block_metadata(BlockPos::new(9, 12, 8)));
        assert_eq!(13, w.get_block_metadata(BlockPos::new(10, 12, 8)));
        assert_eq!(12, w.get_block_metadata(BlockPos::new(11, 12, 8)));
    }

    #[test]
    fn wire_dies_back_to_zero_when_the_lever_is_switched_off_again() {
        let mut w = wire_world(3);

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, floor_lever);
        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));

        assert!(activate(&mut w, BlockPos::new(7, 12, 8)));

        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(9, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(10, 12, 8)));
    }

    #[test]
    fn a_redstone_torch_goes_out_when_the_block_it_stands_on_is_powered() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::TorchRedstoneOn, 5);
        assert!(is_block_indirectly_getting_powered(
            &w,
            BlockPos::new(8, 13, 8)
        ));

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::Lever, 2);
        assert!(activate(&mut w, BlockPos::new(7, 11, 8)));

        w.time += 2;
        w.tick_updates();

        assert_eq!(
            Block::TorchRedstoneOff,
            w.get_block(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn a_wire_crossing_under_a_normal_cube_climbs_to_wire_on_top_of_it() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(9, 12, 8), Block::Stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::RedstoneWire);
        w.set_block_with_notify(BlockPos::new(9, 13, 8), Block::RedstoneWire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, floor_lever);

        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(14, w.get_block_metadata(BlockPos::new(9, 13, 8)));
    }

    #[test]
    fn a_repeater_relays_a_signal_only_in_the_direction_it_faces() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::RedstoneWire);
        w.set_block_and_metadata_with_notify(BlockPos::new(9, 12, 8), Block::RepeaterOff, 1);
        w.set_block_with_notify(BlockPos::new(10, 12, 8), Block::RedstoneWire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, floor_lever);

        assert_eq!(0, w.get_block_metadata(BlockPos::new(10, 12, 8)));

        w.time += 2;
        w.tick_updates();

        assert_eq!(Block::RepeaterOn, w.get_block(BlockPos::new(9, 12, 8)));
        assert_eq!(15, w.get_block_metadata(BlockPos::new(10, 12, 8)));
    }

    #[test]
    fn a_repeater_ignores_a_signal_arriving_at_its_output_side() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(9, 12, 8), Block::RepeaterOff, 1);
        w.set_block_with_notify(BlockPos::new(10, 12, 8), Block::RedstoneWire);
        w.set_block_and_metadata_with_notify(BlockPos::new(11, 12, 8), Block::Lever, floor_lever);

        w.time += 4;
        w.tick_updates();

        assert_eq!(Block::RepeaterOff, w.get_block(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn right_clicking_a_repeater_cycles_its_delay_through_four_settings() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::RepeaterOff, 3);

        for expected in [1u8, 2, 3, 0] {
            assert!(activate(&mut w, BlockPos::new(8, 12, 8)));
            assert_eq!(
                expected,
                block::repeater_delay(w.get_block_metadata(BlockPos::new(8, 12, 8)))
            );
            assert_eq!(
                3,
                block::repeater_facing(w.get_block_metadata(BlockPos::new(8, 12, 8)))
            );
        }
    }

    #[test]
    fn a_button_pops_back_out_after_its_twenty_tick_hold() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(7, 12, 8), Block::Stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::Button, 1);

        assert!(activate(&mut w, BlockPos::new(8, 12, 8)));
        assert!(block::is_powered(
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        ));

        w.time += 20;
        w.tick_updates();

        assert!(!block::is_powered(
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        ));
    }

    #[test]
    fn a_powered_wire_opens_a_wooden_door_and_closes_it_again() {
        let mut w = flat_world(12);

        assert!(block_update::place_door(
            &mut w,
            BlockPos::new(9, 12, 8),
            Block::DoorWood,
            0.0
        ));
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::RedstoneWire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, 5);
        assert!(activate(&mut w, BlockPos::new(7, 12, 8)));

        assert!(block::door_is_open(
            w.get_block_metadata(BlockPos::new(9, 12, 8))
        ));

        assert!(activate(&mut w, BlockPos::new(7, 12, 8)));

        assert!(!block::door_is_open(
            w.get_block_metadata(BlockPos::new(9, 12, 8))
        ));
    }

    #[test]
    fn breaking_a_lever_drops_the_power_it_was_holding_up() {
        let mut w = wire_world(2);

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::Lever, floor_lever);
        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));

        w.set_block_with_notify(BlockPos::new(7, 12, 8), Block::Air);

        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn a_lever_with_nothing_to_hang_on_pops_off_the_wall() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(7, 12, 8), Block::Stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::Lever, 1);
        assert_eq!(Block::Lever, w.get_block(BlockPos::new(8, 12, 8)));

        w.set_block_with_notify(BlockPos::new(7, 12, 8), Block::Air);

        assert_eq!(Block::Air, w.get_block(BlockPos::new(8, 12, 8)));
    }

    fn armed_dispenser(w: &mut World, facing: u8) {
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::Dispenser);
        w.set_block_metadata_with_notify(BlockPos::new(8, 12, 8), facing);
        let state = w.add_dispenser(BlockPos::new(8, 12, 8));
        *state.slot(0) = Some(world::Stack {
            id: world::Id::block(Block::Cobblestone),
            count: 3,
            meta: 0,
        });
    }

    #[test]
    fn a_lever_powering_a_dispenser_makes_it_hand_one_item_out_four_ticks_later() {
        let mut w = flat_world(12);
        armed_dispenser(&mut w, Side::South as u8);

        w.set_block(BlockPos::new(7, 12, 8), Block::Stone);
        w.set_block_and_metadata_with_notify(
            BlockPos::new(7, 12, 8),
            Block::Lever,
            5 | block::power_bit,
        );
        assert_eq!(0, w.dispensed.len());

        w.time += Block::Dispenser.tick_rate() as i64;
        w.tick_updates();

        assert_eq!(1, w.dispensed.len());
        let shot = w.dispensed[0];
        assert_eq!(world::Id::block(Block::Cobblestone), shot.stack.id);
        assert_eq!(1, shot.stack.count);
        assert_eq!([0, 1], shot.step);
        assert_eq!(
            2,
            w.dispenser_at(BlockPos::new(8, 12, 8))
                .unwrap()
                .items[0]
                .unwrap()
                .count
        );
    }

    #[derive(Default)]
    struct SoundLog {
        key: &'static str,
        pitch: f32,
        count: usize,
    }

    impl SoundSink for SoundLog {
        fn play_sound(&mut self, sound: assets::Sound, _at: Vec3, _volume: f32, pitch: f32) {
            self.key = sound.key;
            self.pitch = pitch;
            self.count += 1;
        }

        fn play_record(&mut self, _name: Option<&str>, _pos: BlockPos) {}
    }

    #[derive(Default)]
    struct AuxSfxLog {
        last: Option<AuxSfx>,
        count: usize,
    }

    impl AuxSfxSink for AuxSfxLog {
        fn play(&mut self, effect: AuxSfx, _pos: BlockPos, _data: i32) {
            self.last = Some(effect);
            self.count += 1;
        }
    }

    #[test]
    fn a_dispenser_signals_a_plain_drop_a_launch_over_an_arrow_and_a_failure_over_nothing() {
        let mut w = flat_world(12);
        armed_dispenser(&mut w, Side::South as u8);

        let heard = Rc::new(RefCell::new(AuxSfxLog::default()));
        let sink: Rc<RefCell<dyn AuxSfxSink>> = heard.clone();
        w.aux_sfx_sink = Some(sink);

        w.dispense(BlockPos::new(8, 12, 8));
        assert_eq!(AuxSfx::DispenserDispense, heard.borrow().last.unwrap());

        w.dispenser_at(BlockPos::new(8, 12, 8))
            .unwrap()
            .slot(0)
            .replace(world::Stack {
                id: world::Id::item(world::Item::Arrow),
                count: 1,
                meta: 0,
            });
        w.dispense(BlockPos::new(8, 12, 8));
        assert_eq!(AuxSfx::DispenserLaunch, heard.borrow().last.unwrap());

        w.dispense(BlockPos::new(8, 12, 8));
        assert_eq!(AuxSfx::DispenserFail, heard.borrow().last.unwrap());

        assert_eq!(3, heard.borrow().count);
    }

    #[test]
    fn an_unpowered_dispenser_is_never_scheduled_and_an_empty_one_queues_nothing() {
        let mut w = flat_world(12);
        armed_dispenser(&mut w, Side::West as u8);

        w.set_block(BlockPos::new(7, 12, 8), Block::Stone);
        w.time += Block::Dispenser.tick_rate() as i64;
        w.tick_updates();
        assert_eq!(0, w.dispensed.len());

        *w.dispenser_at(BlockPos::new(8, 12, 8))
            .unwrap()
            .slot(0) = None;
        w.set_block_and_metadata_with_notify(
            BlockPos::new(7, 12, 8),
            Block::Lever,
            5 | block::power_bit,
        );
        w.time += Block::Dispenser.tick_rate() as i64;
        w.tick_updates();
        assert_eq!(0, w.dispensed.len());
    }

    #[test]
    fn a_dispenser_walled_in_on_one_side_turns_away_from_the_wall_when_it_is_placed() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(8, 12, 7), Block::Stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::Dispenser);
        assert_eq!(
            Side::South as u8,
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        );

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::Air);
        w.set_block(BlockPos::new(8, 12, 7), Block::Air);
        w.set_block(BlockPos::new(9, 12, 8), Block::Stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::Dispenser);
        assert_eq!(
            Side::West as u8,
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn redstone_ore_lights_up_when_touched_and_goes_dark_on_its_own() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(8, 12, 8), Block::OreRedstone);
        light_redstone_ore(&mut w, BlockPos::new(8, 12, 8));
        assert_eq!(
            Block::OreRedstoneGlowing,
            w.get_block(BlockPos::new(8, 12, 8))
        );

        w.schedule_block_update(
            BlockPos::new(8, 12, 8),
            Block::OreRedstoneGlowing,
            Block::OreRedstoneGlowing.tick_rate(),
        );
        w.time += 30;
        w.tick_updates();

        assert_eq!(Block::OreRedstone, w.get_block(BlockPos::new(8, 12, 8)));
    }

    #[derive(Default)]
    struct ProbeStub {
        occupied: bool,
        asked_living_only: bool,
    }

    impl EntityProbe for ProbeStub {
        fn any_in_box(&mut self, _box: Aabb, living_only: bool) -> bool {
            self.asked_living_only = living_only;
            self.occupied
        }
    }

    #[test]
    fn a_pressure_plate_holds_power_while_it_is_stood_on_and_springs_back_after() {
        let mut w = flat_world(12);

        let stub = Rc::new(RefCell::new(ProbeStub::default()));
        let probe: Rc<RefCell<dyn EntityProbe>> = stub.clone();
        w.entity_probe = Some(probe);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::PressurePlatePlanks);
        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::RedstoneWire);

        stub.borrow_mut().occupied = true;
        on_entity_collided(&mut w, BlockPos::new(8, 12, 8));

        assert_eq!(1, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(15, w.get_block_metadata(BlockPos::new(9, 12, 8)));

        stub.borrow_mut().occupied = false;
        w.time += 20;
        w.tick_updates();

        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn a_stone_plate_only_listens_for_mobs_where_a_wooden_one_listens_for_anything() {
        let mut w = flat_world(12);

        let stub = Rc::new(RefCell::new(ProbeStub::default()));
        let probe: Rc<RefCell<dyn EntityProbe>> = stub.clone();
        w.entity_probe = Some(probe);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::PressurePlateStone);
        on_entity_collided(&mut w, BlockPos::new(8, 12, 8));
        assert!(stub.borrow().asked_living_only);

        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::PressurePlatePlanks);
        on_entity_collided(&mut w, BlockPos::new(9, 12, 8));
        assert!(!stub.borrow().asked_living_only);
    }

    #[test]
    fn a_redstone_torch_flicked_on_and_off_too_many_times_burns_out() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::TorchRedstoneOn, 5);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::Lever, 2);

        for _ in 0..7 {
            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
            assert_eq!(
                Block::TorchRedstoneOff,
                w.get_block(BlockPos::new(8, 12, 8))
            );

            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
            assert_eq!(
                Block::TorchRedstoneOn,
                w.get_block(BlockPos::new(8, 12, 8))
            );
        }

        assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
        w.time += 2;
        w.tick_updates();
        assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
        w.time += 2;
        w.tick_updates();

        assert_eq!(
            Block::TorchRedstoneOff,
            w.get_block(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn a_lever_clicks_up_when_it_is_thrown_and_down_again_when_it_is_dropped() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::Lever, 5);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        let sink: Rc<RefCell<dyn SoundSink>> = heard.clone();
        w.sound_sink = Some(sink);

        assert!(activate(&mut w, BlockPos::new(8, 12, 8)));
        assert_eq!(assets::sounds::random::click.key, heard.borrow().key);
        assert_eq!(click_on_pitch, heard.borrow().pitch);

        assert!(activate(&mut w, BlockPos::new(8, 12, 8)));
        assert_eq!(click_off_pitch, heard.borrow().pitch);
        assert_eq!(2, heard.borrow().count);
    }

    #[test]
    fn a_button_clicks_in_when_it_is_pressed_and_out_again_when_it_pops_back() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(7, 12, 8), Block::Stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::Button, 1);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        let sink: Rc<RefCell<dyn SoundSink>> = heard.clone();
        w.sound_sink = Some(sink);

        assert!(activate(&mut w, BlockPos::new(8, 12, 8)));
        assert_eq!(assets::sounds::random::click.key, heard.borrow().key);
        assert_eq!(click_on_pitch, heard.borrow().pitch);

        w.time += 20;
        w.tick_updates();

        assert_eq!(click_off_pitch, heard.borrow().pitch);
        assert_eq!(2, heard.borrow().count);
    }

    #[test]
    fn a_pressure_plate_clicks_down_under_a_step_and_up_again_when_it_springs_back() {
        let mut w = flat_world(12);

        let stub = Rc::new(RefCell::new(ProbeStub::default()));
        let probe: Rc<RefCell<dyn EntityProbe>> = stub.clone();
        w.entity_probe = Some(probe);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::PressurePlatePlanks);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        let sink: Rc<RefCell<dyn SoundSink>> = heard.clone();
        w.sound_sink = Some(sink);

        stub.borrow_mut().occupied = true;
        on_entity_collided(&mut w, BlockPos::new(8, 12, 8));
        assert_eq!(assets::sounds::random::click.key, heard.borrow().key);
        assert_eq!(click_on_pitch, heard.borrow().pitch);

        stub.borrow_mut().occupied = false;
        w.time += 20;
        w.tick_updates();

        assert_eq!(click_off_pitch, heard.borrow().pitch);
        assert_eq!(2, heard.borrow().count);
    }

    #[test]
    fn a_torch_that_burns_out_leaves_a_puff_of_smoke_where_it_stood() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::TorchRedstoneOn, 5);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::Lever, 2);

        for _ in 0..8 {
            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();

            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
        }

        assert_eq!(
            Block::TorchRedstoneOff,
            w.get_block(BlockPos::new(8, 12, 8))
        );
        assert_eq!(1, w.burnt_out.len());
        assert_eq!(BlockPos::new(8, 12, 8), w.burnt_out[0]);
    }
}
