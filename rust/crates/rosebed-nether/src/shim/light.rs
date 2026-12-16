//! PORT-STUB: the `light.zig` pieces the ported modules touch, extracted from
//! `src/world/light.zig`.
//!
//! Only column skylight (used by `mushroomCanStayAt`) and a relight stub are
//! included; the real lighting engine is not ported here.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::Block;
use crate::shim::world::World;

pub fn opacity(id: Block) -> u8 {
    match id {
        Block::FlowingWater | Block::StationaryWater => 3,
        Block::FlowingLava | Block::StationaryLava => 255,
        _ => {
            if id.is_opaque_cube() {
                255
            } else {
                0
            }
        }
    }
}

pub fn column_sky_light(world: &World, pos: BlockPos) -> i32 {
    let mut value: i32 = 15;
    let mut above: i32 = 127;
    while above > pos.y {
        value -= opacity(world.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
        if value <= 0 {
            return 0;
        }
        above -= 1;
    }
    value
}

/// PORT-STUB: `light.relightChunk` is not ported. Doing nothing leaves the
/// stored light arrays at their initial values.
pub fn relight_chunk(_world: &mut World, _chunk_x: i32, _chunk_z: i32) {}
