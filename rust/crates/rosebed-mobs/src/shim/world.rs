//! Adapter over the real `rosebed-world`, `rosebed-block`, `rosebed-chunk` and
//! `rosebed-light` ports.
//!
//! `World`, `Chunk`, `Block`, `Material`, `Difficulty`, `ChunkCoord`, `Stack`
//! and `Biome` are the real types now. Only the pieces the ported `world`
//! package modules still lack a shared home for stay local, each marked
//! `// PORT-STUB:` with the exact reason.

pub use rosebed_block::block::{Block, Material};
pub use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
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

    use rosebed_core::world::block_pos::BlockPos;

    use super::World;

    pub use rosebed_light::light::{BRIGHTNESS_TABLE, brightness_table};

    /// PORT-STUB: `rosebed-light`'s `levelAt`/`brightnessAt` take the concrete
    /// `rosebed_light::light::world::World` container; that crate cannot name
    /// `rosebed-world::World` because it (dev-)depends on it. These two are
    /// pure reads over the stored nibbles, mirrored here against the real
    /// `World` exactly like `rosebed-light` computes them.
    pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
    }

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
    //! PORT-STUB: `rosebed-world`'s `behavior_shims::block_update` does not
    //! port `bedRespawnSpot` (its bed helpers live with the Player port, which
    //! takes a different world API), so the small search stays here.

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
    //! PORT-STUB: `rosebed-pathfinder` is a standalone port bound to its own
    //! `World` container (it only depends on `rosebed-core`), so its
    //! `to_position` cannot take a `rosebed-world::World`. The A* search is not
    //! duplicated here: `to_position` always finds no path, as before.

    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    use crate::shim::{Gpa, MobResult};

    use super::World;

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Mob {
        pub min_x: f64,
        pub min_y: f64,
        pub min_z: f64,
        pub width: f32,
        pub height: f32,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Path {
        pub points: Vec<BlockPos>,
        pub index: usize,
    }

    impl Path {
        pub fn deinit(&mut self, _gpa: Gpa) {
            self.points.clear();
        }

        pub fn increment_index(&mut self) {
            self.index += 1;
        }

        pub fn is_finished(&self) -> bool {
            self.index >= self.points.len()
        }

        pub fn destination(&self) -> Option<BlockPos> {
            self.points.last().copied()
        }

        pub fn position(&self, _mob: Mob) -> Vec3 {
            let point = self.points[self.index];
            Vec3::new(point.x as f64, point.y as f64, point.z as f64)
        }
    }

    pub fn to_position(
        _gpa: Gpa,
        _world_map: &World,
        _mob: Mob,
        _target_x: f64,
        _target_y: f64,
        _target_z: f64,
        _max_distance: f32,
    ) -> MobResult<Option<Path>> {
        Ok(None)
    }

    pub fn to_block(
        gpa: Gpa,
        world_map: &World,
        mob: Mob,
        pos: BlockPos,
        max_distance: f32,
    ) -> MobResult<Option<Path>> {
        to_position(
            gpa,
            world_map,
            mob,
            pos.x as f64,
            pos.y as f64,
            pos.z as f64,
            max_distance,
        )
    }
}

// PORT-STUB: `world.Dimension` (`src/world/gen/generator.zig`) is not part of
// `rosebed-world`; the two variants the spawner compares against stay here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dimension {
    #[default]
    Overworld,
    Nether,
}
