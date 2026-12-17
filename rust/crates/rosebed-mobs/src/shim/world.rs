//! Adapter over the real `rosebed-world`, `rosebed-block`, `rosebed-chunk` and
//! `rosebed-light` ports.
//!
//! `World`, `Chunk`, `Block`, `Material`, `Difficulty`, `ChunkCoord`, `Stack`,
//! `Biome` and `Dimension` are the real types now. Only the pieces the ported
//! `world` package modules still lack a shared home for stay local, each marked
//! `// PORT-STUB:` with the exact reason.

pub use rosebed_block::block::{Block, Material};
pub use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
pub use rosebed_core::world::dimension::Dimension;
pub use rosebed_world::stack_shim::Stack;
pub use rosebed_world::world::{ChunkCoord, Difficulty, World};
pub use rosebed_worldgen::biome::Biome;

pub mod biome {
    //! `src/world/gen/biome.zig` is `rosebed_worldgen::biome`.

    pub use rosebed_worldgen::biome::*;

    // PORT-STUB: the real crate has no `std.enums.values` equivalent; this is
    // the declaration-order list the ported tests iterate.
    pub const VALUES: [Biome; 10] = [
        Biome::Tundra,
        Biome::Savanna,
        Biome::Desert,
        Biome::Swampland,
        Biome::Taiga,
        Biome::Shrubland,
        Biome::Forest,
        Biome::Plains,
        Biome::SeasonalForest,
        Biome::Rainforest,
    ];
}

pub mod mob_spawner {
    //! `src/world/mob_spawner.zig` is `rosebed_world::tile_shims::mob_spawner`.

    pub use rosebed_world::tile_shims::mob_spawner::MobSpawner;

    // The real port uses the Zig field names (lowercase); the ported game code
    // here keeps the constant names it was written against.
    pub const INITIAL_DELAY: i32 = rosebed_world::tile_shims::mob_spawner::initial_delay;
    pub const IDLE_DELAY: i32 = rosebed_world::tile_shims::mob_spawner::idle_delay;
    pub const DELAY_FLOOR: i32 = rosebed_world::tile_shims::mob_spawner::delay_floor;
    pub const DELAY_SPREAD: i32 = rosebed_world::tile_shims::mob_spawner::delay_spread;
    pub const SPIN_NUMERATOR: f64 = rosebed_world::tile_shims::mob_spawner::spin_numerator;
    pub const SPIN_DENOMINATOR: f64 = rosebed_world::tile_shims::mob_spawner::spin_denominator;
    pub const MAX_MOB_NAME: usize = rosebed_world::tile_shims::mob_spawner::max_mob_name;
}

pub mod tile {
    //! `src/world/tile.zig` is `rosebed_world::tile_shims::tile`.

    pub use rosebed_world::tile_shims::tile::{header, is_kind, position};
}

pub mod light {
    //! Lighting queries over the real `rosebed-world::World`.
    //!
    //! `rosebed-light`'s engine is generic over its `LightWorld` trait and
    //! `rosebed-world` implements that trait for `World`, so the queries are
    //! the engine's own.

    use super::World;

    pub use rosebed_light::light::{BRIGHTNESS_TABLE, brightness_at, brightness_table, level_at};

    /// The real relight lives in `rosebed-world`'s light bridge.
    pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
        rosebed_world::light_bridge::relight_chunk(world_map, chunk_x, chunk_z);
    }
}

pub mod testing {
    //! `flatWorld` from `src/world/testing.zig`.

    use rosebed_chunk::chunk::WIDTH;

    use super::{Block, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }
}

pub mod block_update {
    //! Only `bedRespawnSpot` from `src/world/block_update.zig`.
    //!
    //! PORT-STUB: `rosebed-block-update` is the real port of
    //! `block_update.zig`, but it is bound to its own local `World` shim (it
    //! does not depend on `rosebed-world`), so its `bed_respawn_spot` cannot
    //! take a `rosebed-world::World`; `rosebed-world`'s
    //! `behavior_shims::block_update` does not carry it either. The small
    //! search stays here, unchanged from the Zig original.

    use rosebed_core::world::block_pos::BlockPos;

    use super::{Block, World};

    const BED_FACING_MASK: u8 = 3;

    fn bed_facing(metadata: u8) -> u8 {
        metadata & BED_FACING_MASK
    }

    fn bed_step(facing: u8) -> [i32; 2] {
        match facing {
            0 => [0, 1],
            1 => [-1, 0],
            2 => [0, -1],
            _ => [1, 0],
        }
    }

    pub fn bed_respawn_spot(world_map: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
        if world_map.get_block(pos) != Block::bed {
            return None;
        }

        let step = bed_step(bed_facing(world_map.get_block_metadata(pos)));
        let mut remaining = skip;

        let mut ring: i32 = 0;
        while ring <= 1 {
            let from_x = pos.x - step[0] * ring - 1;
            let from_z = pos.z - step[1] * ring - 1;

            let mut sx = from_x;
            while sx <= from_x + 2 {
                let mut sz = from_z;
                while sz <= from_z + 2 {
                    if world_map
                        .get_block(BlockPos::new(sx, pos.y - 1, sz))
                        .is_opaque_cube()
                        && world_map.get_block(BlockPos::new(sx, pos.y, sz)) == Block::air
                        && world_map.get_block(BlockPos::new(sx, pos.y + 1, sz)) == Block::air
                    {
                        if remaining <= 0 {
                            return Some([sx, pos.y, sz]);
                        }
                        remaining -= 1;
                    }
                    sz += 1;
                }
                sx += 1;
            }
            ring += 1;
        }
        None
    }
}

pub mod pathfinder {
    //! `src/world/pathfinder.zig` is `rosebed_pathfinder::pathfinder`, which
    //! searches the real `rosebed-world::World` directly.

    pub use rosebed_pathfinder::pathfinder::{Mob, Path, to_block, to_position};
}

// `Dimension` (`src/world/gen/generator.zig`) is the canonical
// `rosebed_core::world::dimension::Dimension`, re-exported at the top of this
// module; the spawner's overworld/nether lists match on it directly.
