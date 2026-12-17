//! Thin adapter over the real `rosebed-world` port.
//!
//! `World` is [`rosebed_world::world::World`] and `Dimension` is the canonical
//! [`rosebed_core::world::dimension::Dimension`]; this module only re-exports
//! them alongside `rosebed-chunk-view`'s port of the `flatWorld` test helper.

pub use rosebed_core::world::dimension::Dimension;
pub use rosebed_world::world::{Difficulty, World};

pub mod testing {
    //! `flatWorld` from `src/world/testing.zig`, ported in `rosebed-chunk-view`
    //! over the same `rosebed-world` `World` and `rosebed-chunk` column.

    pub use rosebed_chunk_view::testing::flat_world;
}
