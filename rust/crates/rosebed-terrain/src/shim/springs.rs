//! PORT-STUB: `springs`, extracted from `src/world/gen/springs.zig`.
//!
//! Only the entry point `TerrainGenerator.decorateChunk` calls is included.
//! Springs rely on the fluid and scheduled-update ports, so nothing is placed.

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use super::GenResult;
use super::world::World;

pub fn generate(world_map: &mut World, pos: BlockPos, liquid_id: Block) -> GenResult<()> {
    let _ = (world_map, pos, liquid_id);
    Ok(())
}
