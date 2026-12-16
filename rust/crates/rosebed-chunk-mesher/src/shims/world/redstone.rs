//! PORT-STUB: the `src/world/redstone.zig` piece the mesher calls:
//! `wireConnections` (with `canProvidePower` and `isPowerProviderOrWire`).

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;

use super::BlockSource;
use super::block;
use super::block::Block;

const WIRES_PROVIDE_POWER: bool = true;

const repeater_output_code: [u8; 4] = [2, 3, 0, 1];

pub fn can_provide_power(id: Block) -> bool {
    match id {
        Block::redstone_wire => WIRES_PROVIDE_POWER,
        Block::lever
        | Block::button
        | Block::pressure_plate_stone
        | Block::pressure_plate_planks => true,
        Block::rail_detector => true,
        Block::torch_redstone_off | Block::torch_redstone_on => true,
        _ => false,
    }
}

fn is_power_provider_or_wire(
    world_map: &impl BlockSource,
    pos: BlockPos,
    code: Option<u8>,
) -> bool {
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

pub fn wire_connections(world_map: &impl BlockSource, pos: BlockPos) -> WireConnections {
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
