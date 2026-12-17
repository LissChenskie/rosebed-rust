//! Port of `src/world/redstone.zig`.
//!
//! The redstone rules (wire power propagation, torches and burnout, repeaters,
//! buttons, pressure plates, doors/trapdoors, dispensers, detector rails and
//! ore lighting) are ported one-to-one from the Zig original. The foundation
//! types are the real workspace ports: `rosebed-block` for the registry,
//! `rosebed-chunk` for chunk storage and `rosebed-world` for the World (wrapped
//! here to route its notification and tick callbacks back into this module,
//! since `rosebed-world` cannot depend on `rosebed-redstone`). The remaining
//! behavior modules are shimmed locally because their ported crates drive
//! their own World shims; each is marked `PORT-STUB` with that reason.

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
        Block::redstone_wire => wires_provide_power(),
        Block::lever | Block::button | Block::pressure_plate_stone | Block::pressure_plate_planks => true,
        Block::rail_detector => true,
        Block::torch_redstone_off | Block::torch_redstone_on => true,
        _ => false,
    }
}

fn is_power_provider_or_wire(world_map: &impl WorldView, pos: BlockPos, code: Option<u8>) -> bool {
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
        Block::redstone_wire => wire_powering_to(world_map, pos, side),
        Block::torch_redstone_on => torch_powering_to(metadata, side),
        Block::lever | Block::button => block::is_powered(metadata),
        Block::rail_detector => metadata & block::rail_flag_bit != 0,
        Block::pressure_plate_stone | Block::pressure_plate_planks => metadata > 0,
        Block::repeater_on => repeater_powering_to(metadata, side),
        _ => false,
    }
}

pub fn is_indirectly_powering_to(world_map: &World, pos: BlockPos, side: Side) -> bool {
    let metadata = world_map.get_block_metadata(pos);
    match world_map.get_block(pos) {
        Block::redstone_wire => wires_provide_power() && wire_powering_to(world_map, pos, side),
        Block::torch_redstone_on | Block::torch_redstone_off => {
            side == Side::Down && is_powering_to(world_map, pos, side)
        }
        Block::rail_detector => metadata & block::rail_flag_bit != 0 && side == Side::Up,
        Block::lever => switch_indirectly_powering_to(metadata, side, true),
        Block::button => switch_indirectly_powering_to(metadata, side, false),
        Block::pressure_plate_stone | Block::pressure_plate_planks => metadata != 0 && side == Side::Up,
        Block::repeater_on => repeater_powering_to(metadata, side),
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
    if world_map.get_block(pos) != Block::redstone_wire {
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
            .notify_blocks_of_neighbor_change(wire, Block::redstone_wire);
    }
}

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
        let time = world_map.time;
        world_map.torch_updates.push(world::TorchUpdate { pos, time });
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

    if id == Block::torch_redstone_on {
        if !suppressed {
            return;
        }
        let metadata = world_map.get_block_metadata(pos);
        world_map.set_block_and_metadata_with_notify(pos, Block::torch_redstone_off, metadata);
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
    world_map.set_block_and_metadata_with_notify(pos, Block::torch_redstone_on, metadata);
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
    world_map.get_block(BlockPos::new(source[0], source[1], source[2])) == Block::redstone_wire
        && world_map.get_block_metadata(BlockPos::new(source[0], source[1], source[2])) > 0
}

fn repeater_tick(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    let powered = repeater_input_powered(world_map, pos, metadata);

    if id == Block::repeater_on && !powered {
        world_map.set_block_and_metadata_with_notify(pos, Block::repeater_off, metadata);
        return;
    }
    if id == Block::repeater_on {
        return;
    }

    world_map.set_block_and_metadata_with_notify(pos, Block::repeater_on, metadata);
    if !powered {
        world_map.schedule_block_update(pos, Block::repeater_on, block::repeater_tick_rate(metadata));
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
    let living_only = world_map.get_block(pos) == Block::pressure_plate_stone;
    (probe.any_in_box)(probe.context, box_, living_only)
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
    if world_map.get_block(pos) != Block::rail_powered {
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

    if id == Block::rail_powered {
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

    if id != Block::rail {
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
        Block::redstone_wire => {
            update_and_propagate_current_strength(world_map, pos);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, 1, 0), Block::redstone_wire);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::redstone_wire);
            notify_wire_ring(world_map, pos);
        }
        Block::torch_redstone_on => notify_around(world_map, pos, id),
        Block::repeater_off | Block::repeater_on => notify_around(world_map, pos, id),
        Block::piston | Block::piston_sticky => piston::on_block_added(world_map, pos),
        _ => {}
    }
}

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
            if !block::is_powered(metadata) {
                return;
            }
            notify_attachment(world_map, pos, id, metadata & block::facing_mask);
        }
        Block::pressure_plate_stone | Block::pressure_plate_planks => {
            if metadata == 0 {
                return;
            }
            world_map.notify_blocks_of_neighbor_change(pos, id);
            world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), id);
        }
        Block::piston_head => piston::on_head_removed(world_map, pos, metadata),
        _ => {}
    }
}

pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos, source: Block) {
    let id = world_map.get_block(pos);
    match id {
        Block::redstone_wire => update_and_propagate_current_strength(world_map, pos),
        Block::torch_redstone_off | Block::torch_redstone_on => {
            world_map.schedule_block_update(pos, id, id.tick_rate());
        }
        Block::repeater_off | Block::repeater_on => {
            let metadata = world_map.get_block_metadata(pos);
            let powered = repeater_input_powered(world_map, pos, metadata);
            if (id == Block::repeater_on) != powered {
                world_map.schedule_block_update(pos, id, block::repeater_tick_rate(metadata));
            }
        }
        Block::door_wood | Block::door_iron => {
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
        Block::trapdoor => {
            if !can_provide_power(source) {
                return;
            }
            let powered = is_block_indirectly_getting_powered(world_map, pos);
            trapdoor_power_change(world_map, pos, powered);
        }
        Block::dispenser => {
            if !can_provide_power(source) {
                return;
            }
            if !dispenser_is_powered(world_map, pos) {
                return;
            }
            world_map.schedule_block_update(pos, id, id.tick_rate());
        }
        Block::note_block => {
            if !can_provide_power(source) {
                return;
            }
            let powered = is_block_getting_powered(world_map, pos);
            note::on_power_change(world_map, pos, powered);
        }
        Block::rail | Block::rail_powered | Block::rail_detector => {
            rail_neighbor_change(world_map, pos, id, source);
        }
        Block::piston | Block::piston_sticky => piston::on_neighbor_change(world_map, pos),
        Block::piston_head => piston::on_head_neighbor_change(world_map, pos),
        _ => {}
    }
}

pub fn handles_tick(id: Block) -> bool {
    matches!(
        id,
        Block::torch_redstone_off
            | Block::torch_redstone_on
            | Block::repeater_off
            | Block::repeater_on
            | Block::button
            | Block::pressure_plate_stone
            | Block::pressure_plate_planks
            | Block::ore_redstone_glowing
            | Block::dispenser
            | Block::rail_detector
    )
}

pub fn tick(world_map: &mut World, pos: BlockPos, id: Block) {
    match id {
        Block::torch_redstone_off | Block::torch_redstone_on => torch_tick(world_map, pos),
        Block::repeater_off | Block::repeater_on => repeater_tick(world_map, pos),
        Block::button => {
            let metadata = world_map.get_block_metadata(pos);
            if !block::is_powered(metadata) {
                return;
            }
            let facing = metadata & block::facing_mask;
            world_map.set_block_metadata_with_notify(pos, facing);
            notify_attachment(world_map, pos, id, facing);
            world_map.play_switch_click(pos, 0.5, click_off_pitch);
        }
        Block::pressure_plate_stone | Block::pressure_plate_planks => {
            if world_map.get_block_metadata(pos) == 0 {
                return;
            }
            plate_settle(world_map, pos);
        }
        Block::ore_redstone_glowing => world_map.set_block_with_notify(pos, Block::ore_redstone),
        Block::dispenser => {
            if dispenser_is_powered(world_map, pos) {
                world_map.dispense(pos);
            }
        }
        Block::rail_detector => {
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
                if world_map.get_block(pos) != Block::rail_detector {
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
    (probe.any_in_box)(probe.context, box_, false)
}

fn set_detector_rail(world_map: &mut World, pos: BlockPos, occupied: bool) {
    let metadata = world_map.get_block_metadata(pos);
    let live = metadata & block::rail_flag_bit != 0;

    if occupied && !live {
        world_map.set_block_metadata_with_notify(pos, metadata | block::rail_flag_bit);
        world_map.notify_blocks_of_neighbor_change(pos, Block::rail_detector);
        world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::rail_detector);
    }

    if !occupied && live {
        world_map.set_block_metadata_with_notify(pos, metadata & block::rail_shape_mask);
        world_map.notify_blocks_of_neighbor_change(pos, Block::rail_detector);
        world_map.notify_blocks_of_neighbor_change(pos.offset(0, -1, 0), Block::rail_detector);
    }

    if occupied {
        world_map.schedule_block_update(pos, Block::rail_detector, Block::rail_detector.tick_rate());
    }
}

pub fn on_entity_collided(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    if id != Block::pressure_plate_stone && id != Block::pressure_plate_planks {
        return;
    }
    if world_map.get_block_metadata(pos) == 1 {
        return;
    }
    plate_settle(world_map, pos);
}

pub fn light_redstone_ore(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::ore_redstone {
        return;
    }
    world_map.set_block_with_notify(pos, Block::ore_redstone_glowing);
}

pub fn activate(world_map: &mut World, pos: BlockPos) -> bool {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    match id {
        Block::lever => {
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
        Block::button => {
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
        Block::repeater_off | Block::repeater_on => {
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
// Shims for behavior crates that are bound to their own World
//
// Each module below stands in for a subsystem whose full port exists in the
// workspace but is bound to that crate's own World shim. Only the items
// redstone.zig actually uses are provided, and their behavior is copied from
// the real Zig source where the redstone tests depend on it.
// ---------------------------------------------------------------------------

// The real workspace port of `src/world/block.zig` (`rosebed-block`). The
// registry, ids, metadata helpers and shape/material classification all come
// from there; nothing is re-stubbed here.
pub mod block {
    pub use rosebed_block::block::{
        Block, Material, Shape, Side, door_facing_from_yaw, door_hinge_step, door_is_open,
        door_is_top, door_open_bit, door_top_bit, dispenser_step, facing_mask, is_powered,
        power_bit, rail_flag_bit, rail_is_sloped, rail_shape, rail_shape_mask, repeater_delay,
        repeater_facing, repeater_facing_from_yaw, repeater_tick_rate, trapdoor_is_open,
        trapdoor_open_bit, trapdoor_support_step,
    };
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

// The real workspace port of `src/world/Chunk.zig` (`rosebed-chunk`): the
// 16x128x16 block/metadata store with the original index layout.
pub mod chunk {
    pub use rosebed_chunk::chunk::*;
}

// Integration layer between the real `rosebed-world` `World` and this crate's
// redstone callbacks. `rosebed-world` cannot depend on `rosebed-redstone`
// (that would be a Cargo cycle), so its `behavior_shims::redstone` hooks are
// no-ops. The wrapper keeps the real World state (chunks, tile entities,
// scheduled ticks, dispensers, sounds) and routes the notification and tick
// paths back into [`super`]; everything else is inherited from the real port.
pub mod world {
    use std::ops::Deref;
    use std::ops::DerefMut;

    use rosebed_core::world::block_pos::BlockPos;

    pub use rosebed_item::item::Item;
    pub use rosebed_world::stack_shim::{Id, Stack};
    pub use rosebed_world::tile_shims::dispenser::Dispenser;
    pub use rosebed_world::world::{
        AuxSfx, AuxSfxSink, Dispensed, EntityProbe, SoundSink, TorchUpdate, World as BaseWorld,
    };

    use super::block::Block;
    use super::chunk;

    /// The real `rosebed-world` World plus the redstone callback glue its
    /// `behavior_shims::redstone` cannot provide (see the module comment).
    #[derive(Default)]
    pub struct World {
        inner: BaseWorld,
    }

    impl Deref for World {
        type Target = BaseWorld;

        fn deref(&self) -> &BaseWorld {
            &self.inner
        }
    }

    impl DerefMut for World {
        fn deref_mut(&mut self) -> &mut BaseWorld {
            &mut self.inner
        }
    }

    impl rosebed_block::world::WorldAccess for World {
        fn set_block_with_notify(&mut self, pos: BlockPos, block: Block) {
            World::set_block_with_notify(self, pos, block);
        }
    }

    impl World {
        pub fn init() -> World {
            World::default()
        }

        pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
            self.set_block_and_metadata_with_notify(pos, id, 0);
        }

        /// From `World.setBlockAndMetadataWithNotify`, with the redstone and
        /// block-update hooks of the original instead of the no-op shims.
        pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
            if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
                return;
            }
            if self
                .inner
                .get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16))
                .is_none()
            {
                return;
            }
            let previous = self.inner.get_block(pos);
            let previous_meta = self.inner.get_block_metadata(pos);
            self.inner.set_block(pos, id);
            if previous != id {
                super::on_block_removed(self, pos, previous, previous_meta);
            }
            self.inner.set_block_metadata(pos, meta);
            // PORT-STUB (kept): `leaf_decay.onBlockRemoved` is still a no-op
            // shim inside `rosebed-world`, and `rosebed-leaf-decay` is typed
            // to its own `World` double (`shims::world`), not a shared trait
            // this `World` could implement.
            self.on_block_added(pos, id);
            self.notify_block_change(pos);
        }

        /// From `World.setBlockMetadataWithNotify`.
        pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
            if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
                return;
            }
            if self
                .inner
                .get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16))
                .is_none()
            {
                return;
            }
            self.inner.set_block_metadata(pos, meta);
            self.notify_block_change(pos);
        }

        /// From `World.notifyBlockChange`; the render-access hook is the real
        /// `markChanged` of `rosebed-world`.
        fn notify_block_change(&mut self, pos: BlockPos) {
            self.inner.mark_changed(pos);
            let id = self.inner.get_block(pos);
            self.notify_blocks_of_neighbor_change(pos, id);
        }

        /// From `World.notifyBlocksOfNeighborChange`.
        pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
            if self.inner.editing_blocks {
                return;
            }
            for [dx, dy, dz] in [
                [-1, 0, 0],
                [1, 0, 0],
                [0, -1, 0],
                [0, 1, 0],
                [0, 0, -1],
                [0, 0, 1],
            ] {
                self.on_neighbor_block_change(pos.offset(dx, dy, dz), source);
            }
        }

        /// From `World.onNeighborBlockChange`: fluid, falling-block and TNT
        /// hooks run inside `rosebed-world`; block-update and redstone run
        /// here.
        fn on_neighbor_block_change(&mut self, pos: BlockPos, source: Block) {
            let id = self.inner.get_block(pos);
            if id.is_liquid() {
                rosebed_world::behavior_shims::fluid::on_neighbor_change(&mut self.inner, pos);
            }
            if id.is_falling() {
                self.inner.schedule_block_update(pos, id, id.tick_rate());
            }
            if id == Block::tnt {
                rosebed_world::behavior_shims::tnt::on_neighbor_change(&mut self.inner, pos, source);
            }
            super::block_update::on_neighbor_change(self, pos);
            super::on_neighbor_change(self, pos, source);
        }

        /// From `World.onBlockAdded` (the redstone and dispenser hooks).
        fn on_block_added(&mut self, pos: BlockPos, id: Block) {
            if id == Block::dispenser {
                let facing = dispenser_default_facing(&self.inner, pos);
                self.set_block_metadata_with_notify(pos, facing);
            }
            super::on_block_added(self, pos, id);
        }

        /// Like `World.scheduleBlockUpdate`, but an immediate update also runs
        /// the redstone tick the `rosebed-world` shim leaves out.
        pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
            let immediate = self.inner.scheduled_updates_are_immediate;
            self.inner.schedule_block_update(pos, id, delay);
            if immediate && self.inner.get_block(pos) == id && super::handles_tick(id) {
                super::tick(self, pos, id);
            }
        }

        /// From `World.tickUpdates`, with the redstone tick routed here.
        pub fn tick_updates(&mut self) {
            self.inner.scheduled.sort_unstable_by_key(|entry| entry.time);

            let mut count: usize = 0;
            while count < self.inner.scheduled.len()
                && count < BaseWorld::MAX_TICKS_PER_UPDATE
                && self.inner.scheduled[count].time <= self.inner.time
            {
                count += 1;
            }
            if count == 0 {
                return;
            }

            self.inner.due.clear();
            self.inner.due.extend_from_slice(&self.inner.scheduled[..count]);
            self.inner.scheduled.drain(..count);
            for entry in &self.inner.due {
                self.inner
                    .scheduled_keys
                    .remove(&rosebed_world::world::ScheduledTickKey {
                        pos: entry.pos,
                        id: entry.id,
                    });
            }

            let due = std::mem::take(&mut self.inner.due);
            for entry in due {
                let pos = entry.pos;
                // `World.LOAD_RADIUS`.
                if !self.inner.chunks_exist(
                    pos.x - 8,
                    pos.y - 8,
                    pos.z - 8,
                    pos.x + 8,
                    pos.y + 8,
                    pos.z + 8,
                ) {
                    continue;
                }
                if self.inner.get_block(pos) != entry.id {
                    continue;
                }
                if entry.id.is_liquid() {
                    rosebed_world::behavior_shims::fluid::tick(&mut self.inner, pos);
                }
                if entry.id.is_falling() {
                    rosebed_world::behavior_shims::block_update::tick_falling(&mut self.inner, pos);
                }
                if super::handles_tick(entry.id) {
                    super::tick(self, pos, entry.id);
                }
                if let Some(hook) = entry.id.def().on_tick {
                    hook(&mut self.inner, pos, entry.id);
                }
            }
        }
    }

    /// From `World.dispenserDefaultFacing`.
    fn dispenser_default_facing(world_map: &BaseWorld, pos: BlockPos) -> u8 {
        use super::block::Side;

        let north = world_map.get_block(pos.offset(0, 0, -1)).is_opaque_cube();
        let south = world_map.get_block(pos.offset(0, 0, 1)).is_opaque_cube();
        let west = world_map.get_block(pos.offset(-1, 0, 0)).is_opaque_cube();
        let east = world_map.get_block(pos.offset(1, 0, 0)).is_opaque_cube();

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

    impl super::WorldView for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            self.inner.get_block(pos)
        }

        fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            self.inner.get_block_metadata(pos)
        }
    }
}

// PORT-STUB (kept): the full `src/world/block_update.zig` port lives in
// `rosebed-block-update`, but that crate drives its own concrete `World`
// container (now built on the real `rosebed-block`, `rosebed-chunk` and
// `rosebed-fluid` ports), not a shared trait this crate's `World` could
// implement, so it cannot be called from here. Only the door/trapdoor
// toggling, door placement and the "pop off when unsupported" pass the
// redstone tests exercise are kept here; the pop path uses the real
// `rosebed-block` drop table and `rosebed-world` tile entities.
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
        if pos.y < 1 || pos.y + 1 >= chunk::HEIGHT as i32 {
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
            Block::torch_redstone_off | Block::torch_redstone_on => torch_can_stay(world_map, pos),
            Block::redstone_wire
            | Block::pressure_plate_stone
            | Block::pressure_plate_planks => {
                world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
            }
            Block::rail | Block::rail_powered | Block::rail_detector => rail::can_stay(world_map, pos),
            Block::repeater_off | Block::repeater_on => {
                world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
            }
            Block::lever => lever_can_stay(world_map, pos) && lever_has_any_support(world_map, pos),
            Block::button => button_can_stay(world_map, pos) && button_has_any_support(world_map, pos),
            Block::door_wood | Block::door_iron => door_can_stay(world_map, pos, id),
            Block::trapdoor => trapdoor_can_stay(world_map, pos),
            _ => true,
        }
    }

    fn pop_if_unsupported(world_map: &mut World, pos: BlockPos, id: Block) {
        if can_stay_at(world_map, pos, id) {
            return;
        }
        let metadata = world_map.get_block_metadata(pos);
        if let Some(stack) = id.drop(metadata, &mut world_map.rand) {
            world_map
                .dropped
                .push(rosebed_world::world::DroppedBlock {
                    pos: BlockPos::new(pos.x, pos.y, pos.z),
                    stack: rosebed_world::stack_shim::Stack {
                        id: rosebed_world::stack_shim::Id::from_numeric(stack.id.numeric()),
                        count: stack.count,
                        meta: stack.meta,
                    },
                });
        }
        if id.is_sign() {
            let _ = world_map.remove_sign(pos);
        }
        world_map.set_block_with_notify(pos, Block::air);
    }

    pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos) {
        let id = world_map.get_block(pos);
        if let Some(hook) = id.def().on_neighbor_change {
            hook(world_map, pos, id);
            if world_map.get_block(pos) != id {
                return;
            }
        }
        pop_if_unsupported(world_map, pos, id);
    }
}

// PORT-STUB (kept): the full `src/world/rail.zig` port lives in
// `rosebed-piston-rail`, but its `rail` module is typed to that crate's own
// `World` shim (and queries power through its own redstone shim), not a
// shared trait this crate's `World` could implement, so it cannot be called
// from here. `can_stay` is copied from the original; `Logic`/`refresh_at`
// stay inert until `rosebed-piston-rail` exposes a world trait.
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
        // PORT-STUB: full track-layout scan omitted; the real `Logic` lives in
        // `rosebed-piston-rail::rail`, typed to its own `World` (see above).
        pub fn at(_world_map: &mut World, _pos: BlockPos) -> Logic {
            Logic { adjacent_tracks: 0 }
        }

        pub fn adjacent_tracks(&self) -> u8 {
            self.adjacent_tracks
        }
    }

    // PORT-STUB: full rail re-layout omitted; the real `refresh_at` lives in
    // `rosebed-piston-rail::rail`, typed to its own `World` (see above).
    pub fn refresh_at(_world_map: &mut World, _pos: BlockPos, _force: bool) {}
}

// PORT-STUB (kept): the full `src/world/piston.zig` port lives in
// `rosebed-piston-rail`, but its `piston` module is typed to that crate's own
// `World` shim, not a shared trait this crate's `World` could implement, so it
// cannot be called from here. `rosebed-world` carries only the moving-piston
// tile state and NBT, not the behavior. The hooks stay inert until
// `rosebed-piston-rail` exposes a world trait.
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

// PORT-STUB (kept): `src/world/note.zig` is ported in `rosebed-tiles`, but its
// `on_power_change` takes that crate's `World` shim, and `rosebed-world` (this
// crate's underlying `World`) already depends on `rosebed-tiles`, so tiles
// cannot depend back on it. `rosebed-world` re-exports only the note state and
// pitch helpers, not the interaction. The hook stays inert until
// `rosebed-tiles` exposes a world trait that `rosebed-world`'s `World` can
// implement.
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
                for x in 0..chunk::WIDTH {
                    for z in 0..chunk::WIDTH {
                        let mut y: u32 = 0;
                        while y < floor_height {
                            chunk.set_block(x as u32, y, z as u32, Block::stone);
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
                Block::redstone_wire,
            );
        }
        w
    }

    const floor_lever: u8 = 5 + block::power_bit;

    #[test]
    fn a_lever_powers_a_wire_run_and_the_signal_fades_one_level_per_block() {
        let mut w = wire_world(4);

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, floor_lever);

        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(14, w.get_block_metadata(BlockPos::new(9, 12, 8)));
        assert_eq!(13, w.get_block_metadata(BlockPos::new(10, 12, 8)));
        assert_eq!(12, w.get_block_metadata(BlockPos::new(11, 12, 8)));
    }

    #[test]
    fn wire_dies_back_to_zero_when_the_lever_is_switched_off_again() {
        let mut w = wire_world(3);

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, floor_lever);
        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));

        assert!(activate(&mut w, BlockPos::new(7, 12, 8)));

        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(9, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(10, 12, 8)));
    }

    #[test]
    fn a_redstone_torch_goes_out_when_the_block_it_stands_on_is_powered() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::torch_redstone_on, 5);
        assert!(is_block_indirectly_getting_powered(
            &w,
            BlockPos::new(8, 13, 8)
        ));

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::lever, 2);
        assert!(activate(&mut w, BlockPos::new(7, 11, 8)));

        w.time += 2;
        w.tick_updates();

        assert_eq!(
            Block::torch_redstone_off,
            w.get_block(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn a_wire_crossing_under_a_normal_cube_climbs_to_wire_on_top_of_it() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(9, 12, 8), Block::stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::redstone_wire);
        w.set_block_with_notify(BlockPos::new(9, 13, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, floor_lever);

        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(14, w.get_block_metadata(BlockPos::new(9, 13, 8)));
    }

    #[test]
    fn a_repeater_relays_a_signal_only_in_the_direction_it_faces() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(9, 12, 8), Block::repeater_off, 1);
        w.set_block_with_notify(BlockPos::new(10, 12, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, floor_lever);

        assert_eq!(0, w.get_block_metadata(BlockPos::new(10, 12, 8)));

        w.time += 2;
        w.tick_updates();

        assert_eq!(Block::repeater_on, w.get_block(BlockPos::new(9, 12, 8)));
        assert_eq!(15, w.get_block_metadata(BlockPos::new(10, 12, 8)));
    }

    #[test]
    fn a_repeater_ignores_a_signal_arriving_at_its_output_side() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(9, 12, 8), Block::repeater_off, 1);
        w.set_block_with_notify(BlockPos::new(10, 12, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(11, 12, 8), Block::lever, floor_lever);

        w.time += 4;
        w.tick_updates();

        assert_eq!(Block::repeater_off, w.get_block(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn right_clicking_a_repeater_cycles_its_delay_through_four_settings() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::repeater_off, 3);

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

        w.set_block(BlockPos::new(7, 12, 8), Block::stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::button, 1);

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
            Block::door_wood,
            0.0
        ));
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::redstone_wire);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, 5);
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

        w.set_block_and_metadata_with_notify(BlockPos::new(7, 12, 8), Block::lever, floor_lever);
        assert_eq!(15, w.get_block_metadata(BlockPos::new(8, 12, 8)));

        w.set_block_with_notify(BlockPos::new(7, 12, 8), Block::air);

        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn a_lever_with_nothing_to_hang_on_pops_off_the_wall() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(7, 12, 8), Block::stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::lever, 1);
        assert_eq!(Block::lever, w.get_block(BlockPos::new(8, 12, 8)));

        w.set_block_with_notify(BlockPos::new(7, 12, 8), Block::air);

        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 12, 8)));
    }

    fn armed_dispenser(w: &mut World, facing: u8) {
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::dispenser);
        w.set_block_metadata_with_notify(BlockPos::new(8, 12, 8), facing);
        let state = w.add_dispenser(BlockPos::new(8, 12, 8));
        *state.slot(0) = Some(world::Stack {
            id: world::Id::Block(Block::cobblestone),
            count: 3,
            meta: 0,
        });
    }

    #[test]
    fn a_lever_powering_a_dispenser_makes_it_hand_one_item_out_four_ticks_later() {
        let mut w = flat_world(12);
        armed_dispenser(&mut w, Side::South as u8);

        w.set_block(BlockPos::new(7, 12, 8), Block::stone);
        w.set_block_and_metadata_with_notify(
            BlockPos::new(7, 12, 8),
            Block::lever,
            5 | block::power_bit,
        );
        assert_eq!(0, w.dispensed.len());

        w.time += Block::dispenser.tick_rate() as i64;
        w.tick_updates();

        assert_eq!(1, w.dispensed.len());
        let shot = w.dispensed[0];
        assert_eq!(world::Id::Block(Block::cobblestone), shot.stack.id);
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

    thread_local! {
        static SOUND_LOG: RefCell<Option<Rc<RefCell<SoundLog>>>> = const { RefCell::new(None) };
        static AUX_LOG: RefCell<Option<Rc<RefCell<AuxSfxLog>>>> = const { RefCell::new(None) };
        static PROBE_STUB: RefCell<Option<Rc<RefCell<ProbeStub>>>> = const { RefCell::new(None) };
    }

    fn record_sound(
        _context: *mut (),
        sound: rosebed_world::assets_shim::Sound,
        _at: Vec3,
        _volume: f32,
        pitch: f32,
    ) {
        SOUND_LOG.with(|slot| {
            if let Some(log) = slot.borrow().as_ref() {
                let mut log = log.borrow_mut();
                log.key = sound.key;
                log.pitch = pitch;
                log.count += 1;
            }
        });
    }

    fn ignore_record(_context: *mut (), _name: Option<&[u8]>, _pos: BlockPos) {}

    fn sound_sink(log: &Rc<RefCell<SoundLog>>) -> SoundSink {
        SOUND_LOG.with(|slot| *slot.borrow_mut() = Some(log.clone()));
        SoundSink {
            context: std::ptr::null_mut(),
            play_sound: record_sound,
            play_record: ignore_record,
        }
    }

    #[derive(Default)]
    struct AuxSfxLog {
        last: Option<AuxSfx>,
        count: usize,
    }

    fn record_aux(_context: *mut (), effect: AuxSfx, _pos: BlockPos, _data: i32) {
        AUX_LOG.with(|slot| {
            if let Some(log) = slot.borrow().as_ref() {
                let mut log = log.borrow_mut();
                log.last = Some(effect);
                log.count += 1;
            }
        });
    }

    fn aux_sink(log: &Rc<RefCell<AuxSfxLog>>) -> AuxSfxSink {
        AUX_LOG.with(|slot| *slot.borrow_mut() = Some(log.clone()));
        AuxSfxSink {
            context: std::ptr::null_mut(),
            play: record_aux,
        }
    }

    #[test]
    fn a_dispenser_signals_a_plain_drop_a_launch_over_an_arrow_and_a_failure_over_nothing() {
        let mut w = flat_world(12);
        armed_dispenser(&mut w, Side::South as u8);

        let heard = Rc::new(RefCell::new(AuxSfxLog::default()));
        w.aux_sfx_sink = Some(aux_sink(&heard));

        w.dispense(BlockPos::new(8, 12, 8));
        assert_eq!(AuxSfx::DispenserDispense, heard.borrow().last.unwrap());

        w.dispenser_at(BlockPos::new(8, 12, 8))
            .unwrap()
            .slot(0)
            .replace(world::Stack {
                id: world::Id::Item(world::Item::arrow),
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

        w.set_block(BlockPos::new(7, 12, 8), Block::stone);
        w.time += Block::dispenser.tick_rate() as i64;
        w.tick_updates();
        assert_eq!(0, w.dispensed.len());

        *w.dispenser_at(BlockPos::new(8, 12, 8))
            .unwrap()
            .slot(0) = None;
        w.set_block_and_metadata_with_notify(
            BlockPos::new(7, 12, 8),
            Block::lever,
            5 | block::power_bit,
        );
        w.time += Block::dispenser.tick_rate() as i64;
        w.tick_updates();
        assert_eq!(0, w.dispensed.len());
    }

    #[test]
    fn a_dispenser_walled_in_on_one_side_turns_away_from_the_wall_when_it_is_placed() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(8, 12, 7), Block::stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::dispenser);
        assert_eq!(
            Side::South as u8,
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        );

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::air);
        w.set_block(BlockPos::new(8, 12, 7), Block::air);
        w.set_block(BlockPos::new(9, 12, 8), Block::stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::dispenser);
        assert_eq!(
            Side::West as u8,
            w.get_block_metadata(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn redstone_ore_lights_up_when_touched_and_goes_dark_on_its_own() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(8, 12, 8), Block::ore_redstone);
        light_redstone_ore(&mut w, BlockPos::new(8, 12, 8));
        assert_eq!(
            Block::ore_redstone_glowing,
            w.get_block(BlockPos::new(8, 12, 8))
        );

        w.schedule_block_update(
            BlockPos::new(8, 12, 8),
            Block::ore_redstone_glowing,
            Block::ore_redstone_glowing.tick_rate(),
        );
        w.time += 30;
        w.tick_updates();

        assert_eq!(Block::ore_redstone, w.get_block(BlockPos::new(8, 12, 8)));
    }

    #[derive(Default)]
    struct ProbeStub {
        occupied: bool,
        asked_living_only: bool,
    }

    fn probe_any_in_box(_context: *mut (), _box: Aabb, living_only: bool) -> bool {
        PROBE_STUB.with(|slot| {
            if let Some(stub) = slot.borrow().as_ref() {
                let mut stub = stub.borrow_mut();
                stub.asked_living_only = living_only;
                stub.occupied
            } else {
                false
            }
        })
    }

    fn probe(stub: &Rc<RefCell<ProbeStub>>) -> EntityProbe {
        PROBE_STUB.with(|slot| *slot.borrow_mut() = Some(stub.clone()));
        EntityProbe {
            context: std::ptr::null_mut(),
            any_in_box: probe_any_in_box,
            closest_player: None,
        }
    }

    #[test]
    fn a_pressure_plate_holds_power_while_it_is_stood_on_and_springs_back_after() {
        let mut w = flat_world(12);

        let stub = Rc::new(RefCell::new(ProbeStub::default()));
        w.entity_probe = Some(probe(&stub));

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::pressure_plate_planks);
        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::redstone_wire);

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
        w.entity_probe = Some(probe(&stub));

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::pressure_plate_stone);
        on_entity_collided(&mut w, BlockPos::new(8, 12, 8));
        assert!(stub.borrow().asked_living_only);

        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::pressure_plate_planks);
        on_entity_collided(&mut w, BlockPos::new(9, 12, 8));
        assert!(!stub.borrow().asked_living_only);
    }

    #[test]
    fn a_redstone_torch_flicked_on_and_off_too_many_times_burns_out() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::torch_redstone_on, 5);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::lever, 2);

        for _ in 0..7 {
            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
            assert_eq!(
                Block::torch_redstone_off,
                w.get_block(BlockPos::new(8, 12, 8))
            );

            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
            assert_eq!(
                Block::torch_redstone_on,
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
            Block::torch_redstone_off,
            w.get_block(BlockPos::new(8, 12, 8))
        );
    }

    #[test]
    fn a_lever_clicks_up_when_it_is_thrown_and_down_again_when_it_is_dropped() {
        let mut w = flat_world(12);

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::lever, 5);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        w.sound_sink = Some(sound_sink(&heard));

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

        w.set_block(BlockPos::new(7, 12, 8), Block::stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::button, 1);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        w.sound_sink = Some(sound_sink(&heard));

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
        w.entity_probe = Some(probe(&stub));
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::pressure_plate_planks);

        let heard = Rc::new(RefCell::new(SoundLog::default()));
        w.sound_sink = Some(sound_sink(&heard));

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

        w.set_block_and_metadata_with_notify(BlockPos::new(8, 12, 8), Block::torch_redstone_on, 5);
        w.set_block_and_metadata_with_notify(BlockPos::new(7, 11, 8), Block::lever, 2);

        for _ in 0..8 {
            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();

            assert!(activate(&mut w, BlockPos::new(7, 11, 8)));
            w.time += 2;
            w.tick_updates();
        }

        assert_eq!(
            Block::torch_redstone_off,
            w.get_block(BlockPos::new(8, 12, 8))
        );
        assert_eq!(1, w.burnt_out.len());
        assert_eq!(BlockPos::new(8, 12, 8), w.burnt_out[0]);
    }
}
