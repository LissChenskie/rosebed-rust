//! Adapters for the parts of `src/world/` the animal modules use.
//!
//! Everything here is a re-export of a real workspace port: `JavaRandom` and
//! `nbt` come from `rosebed-core`, `Block` from `rosebed-block`, `Chunk` from
//! `rosebed-chunk`, `Item` from `rosebed-item`, `World` from `rosebed-world`,
//! the `Id`/`Stack` pair from `rosebed-world`'s stack adapter and the animal
//! records from `rosebed-entity-nbt`. The `testing` fixture is
//! `rosebed-chunk-view`'s port of `src/world/testing.zig`.

pub use rosebed_block::block::Block;
pub use rosebed_chunk::chunk::Chunk;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::nbt;
pub use rosebed_entity_nbt::entity_nbt;
pub use rosebed_item::item::Item;
pub use rosebed_world::stack_shim::{Id, Stack};
pub use rosebed_world::world::World;

pub mod testing {
    //! `flatWorld` from `src/world/testing.zig`, ported in `rosebed-chunk-view`.

    pub use rosebed_chunk_view::testing::flat_world;
}
