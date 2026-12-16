//! PORT-STUB: `dungeons`, extracted from `src/world/gen/dungeons.zig`.
//!
//! Only the entry point `TerrainGenerator.decorateChunk` calls is included.
//! Dungeon rooms need chests, mob spawners and entity NBT, which are not
//! ported here; nothing is generated and the RNG is left untouched.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use super::GenResult;
use super::world::World;

pub fn generate(world_map: &mut World, rand: &mut JavaRandom, pos: BlockPos) -> GenResult<bool> {
    let _ = (world_map, rand, pos);
    Ok(false)
}
