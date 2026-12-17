//! PORT-STUB: `src/world/light.zig` for the mesher.
//!
//! The light rules are the real `rosebed-light` port ([`emission`] here, plus
//! the shared brightness table), and relighting a chunk goes through
//! `rosebed-world`'s `light_bridge` onto the real engine.
//!
//! Only [`level_at`]/[`brightness_at`] stay local: the real ones take the
//! concrete `rosebed_light::light::world::World`, while the mesher samples
//! through a borrowed [`ChunkView`](super::ChunkView) (and the tests through
//! the real `World`), so it cannot hand the engine that container per lookup.

pub use rosebed_light::light::emission;

use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::world::World;

use super::LightSource;

fn stored_level_at(world_map: &impl LightSource, pos: BlockPos) -> u8 {
    let sky = world_map
        .get_sky_light(pos)
        .saturating_sub(world_map.skylight_subtracted());
    sky.max(world_map.get_block_light(pos))
}

fn borrows_neighbor_light(id: rosebed_block::block::Block) -> bool {
    use rosebed_block::block::Block;
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world_map: &impl LightSource, pos: BlockPos) -> u8 {
    if !borrows_neighbor_light(world_map.get_block(pos)) {
        return stored_level_at(world_map, pos);
    }
    let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
    level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
    level
}

pub fn brightness_at(world_map: &impl LightSource, pos: BlockPos, minimum: u8) -> f32 {
    world_map.brightness()[level_at(world_map, pos).max(minimum) as usize]
}

/// `relightChunk`, run by the real `rosebed-light` engine through the
/// `rosebed-world` bridge (which only moves the 3x3 chunk neighbourhood in and
/// out of the engine's own world container).
pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
    rosebed_world::light_bridge::relight_chunk(world_map, chunk_x, chunk_z);
}
