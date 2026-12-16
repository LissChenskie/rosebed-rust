//! PORT-STUB: `lakes`, extracted from `src/world/gen/lakes.zig`.
//!
//! Only the entry point `TerrainGenerator.decorateChunk` calls is included.
//! Lake blobs need the lighting and fluid ports, so nothing is generated, the
//! RNG is left untouched and `false` (nothing placed) is returned.

use rosebed_block::block::Block;
use rosebed_core::world::java_random::JavaRandom;

use super::world::World;

pub fn generate(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x_in: i32,
    y_in: i32,
    z_in: i32,
    liquid_id: Block,
) -> bool {
    let _ = (world_map, rand, x_in, y_in, z_in, liquid_id);
    false
}
