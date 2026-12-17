//! Adapter over the real workspace world ports.
//!
//! `World`/`Difficulty` are `rosebed-world`, `Block` is `rosebed-block`,
//! `Chunk` is `rosebed-chunk`, `BlockPos`/`JavaRandom`/NBT are `rosebed-core`,
//! the entity save records are `rosebed-entity-nbt`, and `Id`/`Stack` are
//! `rosebed-world`'s item bridge. Only the helpers the dependency crates cannot
//! host stay local; each is marked `PORT-STUB:` with the exact reason.

pub use rosebed_block::block::Block;
pub use rosebed_chunk::chunk::Chunk;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_item::item::Item;
pub use rosebed_world::stack_shim::{Id, Stack};
pub use rosebed_world::world::{Difficulty, World};

pub use rosebed_chunk::chunk::{HEIGHT as CHUNK_HEIGHT, WIDTH as CHUNK_WIDTH};

pub mod block {
    //! `src/world/block.zig` is the real `rosebed-block` port.

    pub use rosebed_block::block::*;
}

pub mod item {
    //! `src/world/item.zig` is the real `rosebed-item` port.

    pub use rosebed_item::item::*;

    // The ported Zig-style call sites use the original field name.
    pub const dye_meta_ink: u16 = rosebed_item::item::DYE_META_INK;
}

pub mod nbt {
    //! `src/world/nbt.zig` is the real `rosebed-core` NBT port.

    pub use rosebed_core::world::nbt::{Compound, List, Tag, TagId};
}

pub mod entity_nbt {
    //! `src/world/entity_nbt.zig` is the real `rosebed-entity-nbt` port.

    pub use rosebed_entity_nbt::entity_nbt::*;
}

pub mod light {
    //! PORT-STUB: brightness reads over the real `rosebed-world::World`.
    //!
    //! `rosebed-light` is the real `light.zig` port, but its `level_at` /
    //! `brightness_at` / `relight_chunk` take the concrete
    //! `rosebed_light::light::world::World` container: `rosebed-light` cannot
    //! name `rosebed_world::World` because it (dev-)depends on it, so a bridge
    //! is required. The relight bridge already lives in `rosebed-world`; the
    //! two brightness reads are mirrored here exactly like the engine computes
    //! them.

    pub use rosebed_light::light::{BRIGHTNESS_TABLE, MAX_LEVEL, brightness_table, opacity};

    use super::{BlockPos, World};

    pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
    }

    pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
        rosebed_world::light_bridge::relight_chunk(world_map, chunk_x, chunk_z);
    }
}

pub mod pathfinder {
    //! PORT-STUB: the real A* search over the real `World`.
    //!
    //! `rosebed-pathfinder` is the real `pathfinder.zig` port, but it is bound
    //! to its own `World`/`Block` container (it depends on `rosebed-core`
    //! alone). This bridge copies only the chunk neighbourhood the search can
    //! reach into that container and runs the real search; no pathfinding
    //! logic is duplicated here.

    use rosebed_block::block::Block;
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_pathfinder::pathfinder as real;
    use rosebed_world::world::World;

    pub use rosebed_pathfinder::pathfinder::{Mob, Path};


    pub fn to_position(
        world_map: &World,
        mob: &Mob,
        target_x: f64,
        target_y: f64,
        target_z: f64,
        max_distance: f32,
    ) -> Option<Path> {
        real::to_position(world_map, mob, target_x, target_y, target_z, max_distance)
    }

    pub fn to_block(world_map: &World, mob: &Mob, pos: BlockPos, max_distance: f32) -> Option<Path> {
        real::to_block(world_map, mob, pos, max_distance)
    }
}

pub mod testing {
    //! PORT-STUB: test world builders.
    //!
    //! `src/world/testing.zig` has no port in `rosebed-world`, so the two
    //! builders the carried-over tests use are kept here, on the real `World`,
    //! `Chunk` and `Block` types.

    use rosebed_chunk::chunk::WIDTH;

    use super::{Block, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
        w
    }

    pub fn stone_floor(sky_light: Option<u8>) -> World {
        let mut w = World::new();
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..WIDTH as u32 {
                    for z in 0..WIDTH as u32 {
                        chunk.set_block(x, 0, z, Block::stone);
                        if let Some(level) = sky_light {
                            chunk.set_sky_light(x, 1, z, level);
                        }
                    }
                }
            }
        }
        w
    }
}

/// The Zig `Id` union has field-style accessors (`.item`, `.block`); the real
/// `rosebed_world::stack_shim::Id` is a plain enum, so the accessors the ported
/// call sites use are provided as an extension trait.
pub trait IdExt {
    fn item(self) -> Item;
    fn block(self) -> Block;
}

impl IdExt for Id {
    fn item(self) -> Item {
        match self {
            Id::Item(item) => item,
            Id::Block(_) => panic!("Id is not an item"),
        }
    }

    fn block(self) -> Block {
        match self {
            Id::Block(block) => block,
            Id::Item(_) => panic!("Id is not a block"),
        }
    }
}