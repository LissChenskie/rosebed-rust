//! Type bridges between this crate's local `World` shim and the `World`
//! containers that the real feature/decoration/nether ports carry.
//!
//! `rosebed-world` sits above `rosebed-terrain`, so the world container cannot
//! come from there. Each feature crate has its own minimal `World`/`Chunk`
//! shim, so the bridge mirrors our chunks into it, lets the real code run and
//! copies the block changes back.

use rosebed_core::world::block_pos::BlockPos;

use super::chunk::{Chunk, HEIGHT, WIDTH};
use super::world::World;

// ---------------------------------------------------------------------------
// Biome (rosebed-worldgen <-> rosebed-decorate)
// ---------------------------------------------------------------------------

pub fn to_decorate_biome(
    biome: rosebed_worldgen::biome::Biome,
) -> rosebed_decorate::decorate::biome::Biome {
    use rosebed_decorate::decorate::biome::Biome as Target;
    use rosebed_worldgen::biome::Biome as Source;
    match biome {
        Source::Tundra => Target::Tundra,
        Source::Savanna => Target::Savanna,
        Source::Desert => Target::Desert,
        Source::Swampland => Target::Swampland,
        Source::Taiga => Target::Taiga,
        Source::Shrubland => Target::Shrubland,
        Source::Forest => Target::Forest,
        Source::Plains => Target::Plains,
        Source::SeasonalForest => Target::SeasonalForest,
        Source::Rainforest => Target::Rainforest,
    }
}

// ---------------------------------------------------------------------------
// rosebed-worldgen-features
// ---------------------------------------------------------------------------

pub fn features_world_from(world: &World) -> rosebed_worldgen_features::shim::World {
    let mut mirror = rosebed_worldgen_features::shim::World::new();
    for (&(chunk_x, chunk_z), chunk) in &world.chunks {
        let target = mirror.create_chunk(chunk_x, chunk_z);
        target.blocks = chunk.blocks;
        target.modified = chunk.modified;
    }
    mirror
}

pub fn copy_back_from_features(
    world: &mut World,
    mirror: &rosebed_worldgen_features::shim::World,
) {
    for (&(chunk_x, chunk_z), chunk) in world.chunks.iter_mut() {
        let Some(source) = mirror.get_chunk(chunk_x, chunk_z) else {
            continue;
        };
        chunk.blocks = source.blocks;
        chunk.modified = source.modified;
    }
}

// ---------------------------------------------------------------------------
// rosebed-decorate
// ---------------------------------------------------------------------------

pub fn decorate_world_from(world: &World) -> rosebed_decorate::decorate::World {
    let mut mirror = rosebed_decorate::decorate::World::new();
    for (&(chunk_x, chunk_z), chunk) in &world.chunks {
        let target = mirror.create_chunk(chunk_x, chunk_z);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    target.set_block(x, y, z, chunk.get_block(x, y, z));
                    let metadata = chunk.get_block_metadata(x, y, z);
                    if metadata != 0 {
                        target.set_block_metadata(x, y, z, metadata);
                    }
                }
            }
        }
    }
    mirror
}

pub fn copy_back_from_decorate(world: &mut World, mirror: &rosebed_decorate::decorate::World) {
    for (&(chunk_x, chunk_z), chunk) in world.chunks.iter_mut() {
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    let pos = BlockPos::new(
                        chunk_x * WIDTH as i32 + x as i32,
                        y as i32,
                        chunk_z * WIDTH as i32 + z as i32,
                    );
                    let block = mirror.get_block(pos);
                    if chunk.get_block(x, y, z) != block {
                        chunk.set_block(x, y, z, block);
                    }
                    let metadata = mirror.get_block_metadata(pos);
                    if metadata != 0 {
                        chunk.set_block_metadata(x, y, z, metadata);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// rosebed-nether
// ---------------------------------------------------------------------------

/// Map a registry block onto the nether crate's minimal `Block` enum.
///
/// The nether shim only names the blocks the nether generator and portal code
/// touch. Anything else collapses to air; nether content never contains such
/// a block, so the loss only shows if a caller feeds an overworld column to
/// the nether generator, which is not a supported use.
pub fn to_nether_block(
    block: rosebed_block::block::Block,
) -> rosebed_nether::shim::block::Block {
    use rosebed_nether::shim::block::Block as Target;
    match block.id() {
        0 => Target::Air,
        1 => Target::Stone,
        2 => Target::Grass,
        3 => Target::Dirt,
        7 => Target::Bedrock,
        8 => Target::FlowingWater,
        9 => Target::StationaryWater,
        10 => Target::FlowingLava,
        11 => Target::StationaryLava,
        13 => Target::Gravel,
        39 => Target::MushroomBrown,
        40 => Target::MushroomRed,
        49 => Target::Obsidian,
        51 => Target::Fire,
        87 => Target::Netherrack,
        88 => Target::SoulSand,
        89 => Target::Glowstone,
        90 => Target::Portal,
        _ => Target::Air,
    }
}

pub fn from_nether_block(
    block: rosebed_nether::shim::block::Block,
) -> rosebed_block::block::Block {
    rosebed_block::block::Block::from_id(block.id())
}

pub fn nether_chunk_from(chunk: &Chunk) -> rosebed_nether::shim::chunk::Chunk {
    // Blocks only: the nether port's shape and decoration passes never touch
    // metadata or lighting, so those stay on the real `rosebed-chunk` column.
    let mut target = rosebed_nether::shim::chunk::Chunk::new(chunk.x, chunk.z);
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            for y in 0..HEIGHT as u32 {
                target.set_block(x, y, z, to_nether_block(chunk.get_block(x, y, z)));
            }
        }
    }
    target
}

pub fn copy_back_from_nether_chunk(
    chunk: &mut Chunk,
    source: &rosebed_nether::shim::chunk::Chunk,
) {
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            for y in 0..HEIGHT as u32 {
                let block = from_nether_block(source.get_block(x, y, z));
                if chunk.get_block(x, y, z) != block {
                    chunk.set_block(x, y, z, block);
                }
            }
        }
    }
}

pub fn nether_world_from(world: &World) -> rosebed_nether::shim::world::World {
    let mut mirror = rosebed_nether::shim::world::World::new();
    for (&(chunk_x, chunk_z), chunk) in &world.chunks {
        let target = mirror
            .chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| rosebed_nether::shim::chunk::Chunk::new(chunk_x, chunk_z));
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    target.set_block(x, y, z, to_nether_block(chunk.get_block(x, y, z)));
                }
            }
        }
    }
    mirror
}

pub fn copy_back_from_nether_world(
    world: &mut World,
    mirror: &rosebed_nether::shim::world::World,
) {
    for (&(chunk_x, chunk_z), chunk) in world.chunks.iter_mut() {
        let Some(source) = mirror.chunks.get(&(chunk_x, chunk_z)) else {
            continue;
        };
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    let block = from_nether_block(source.get_block(x, y, z));
                    if chunk.get_block(x, y, z) != block {
                        chunk.set_block(x, y, z, block);
                    }
                }
            }
        }
    }
}

pub fn from_nether_sample(
    sample: rosebed_nether::shim::climate::Sample,
) -> rosebed_worldgen::climate::Sample {
    rosebed_worldgen::climate::Sample {
        temperature: sample.temperature,
        humidity: sample.humidity,
    }
}
