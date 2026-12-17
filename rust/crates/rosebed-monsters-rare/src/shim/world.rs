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
    //! `src/world/light.zig` is the real `rosebed-light` port.
    //!
    //! The engine is generic over `LightWorld`, and `rosebed-world` implements
    //! that trait for its `World`, so the queries run directly on the real
    //! `World` with no bridge.

    pub use rosebed_light::light::{
        BRIGHTNESS_TABLE, MAX_LEVEL, brightness_at, brightness_table, level_at, opacity,
        relight_chunk,
    };
}

pub mod pathfinder {
    //! `src/world/pathfinder.zig` is the real `rosebed-pathfinder` port, which
    //! takes the real `rosebed-world::World` directly.

    pub use rosebed_pathfinder::pathfinder::{Mob, Path, Size, to_block, to_position};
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