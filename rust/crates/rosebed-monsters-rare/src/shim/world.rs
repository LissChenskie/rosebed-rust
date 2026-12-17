//! Adapter over the real workspace world ports.
//!
//! `World`/`Difficulty` are `rosebed-world`, `Block` is `rosebed-block`,
//! `Chunk` is `rosebed-chunk`, `BlockPos`/`JavaRandom`/NBT are `rosebed-core`,
//! the entity save records are `rosebed-entity-nbt`, and `Id`/`Stack` are
//! `rosebed-world`'s item bridge. Everything here is a re-export; no local
//! stand-ins remain.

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
    //! `src/world/testing.zig` is the real `rosebed-chunk-view::testing` port,
    //! built on the same `rosebed-world` `World`, `rosebed-chunk` chunk
    //! column, `rosebed-block` registry and key-only `Sound` this crate uses.

    pub use rosebed_chunk_view::testing::{flat_world, stone_floor};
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