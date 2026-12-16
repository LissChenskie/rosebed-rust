//! PORT-STUB: `decorate`, extracted from `src/world/gen/decorate.zig`.
//!
//! `treeCountFor` is ported because it is small, pure and draws from the
//! shared `JavaRandom`; the patch/vein/tree/plant placers are stubs because
//! they need the full block-behavior and lighting ports. Their signatures are
//! copied from the Zig source. Since the stubs draw no random numbers, the
//! decorator RNG stream diverges from the original after the first stubbed
//! call.

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_worldgen::biome::Biome;

use super::world::World;

pub fn tree_count_for(rand: &mut JavaRandom, density_noise: f64, surface_biome: Biome) -> i32 {
    let from_noise: i32 = ((density_noise / 8.0 + rand.next_double() * 4.0 + 4.0) / 3.0) as i32;

    let mut count: i32 = 0;
    if rand.next_int_bound(10) == 0 {
        count += 1;
    }

    count
        + match surface_biome {
            Biome::Forest | Biome::Rainforest | Biome::Taiga => from_noise + 5,
            Biome::SeasonalForest => from_noise + 2,
            Biome::Desert | Biome::Tundra | Biome::Plains => -20,
            _ => 0,
        }
}

pub fn generate_clay_patches(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
) {
    // PORT-STUB: clay vein blobs are not ported.
    let _ = (world_map, chunk_x, chunk_z, rand);
}

pub fn generate_ore_veins(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
) {
    // PORT-STUB: ore vein blobs are not ported.
    let _ = (world_map, chunk_x, chunk_z, rand);
}

pub fn generate_trees(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
    count: i32,
) {
    // PORT-STUB: tree placement is not ported.
    let _ = (world_map, chunk_x, chunk_z, rand, surface_biome, count);
}

pub fn generate_surface_plants(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
) {
    // PORT-STUB: flower/tall-grass/cactus/reed patches are not ported.
    let _ = (world_map, chunk_x, chunk_z, rand, surface_biome);
}

pub fn generate_flower_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
    flower_id: Block,
    stay_check: fn(&World, BlockPos) -> bool,
) {
    // PORT-STUB: flower patches are not ported.
    let _ = (world_map, rand, pos, flower_id, stay_check);
}
