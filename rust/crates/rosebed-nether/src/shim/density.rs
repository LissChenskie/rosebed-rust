//! Re-export of the real `rosebed-worldgen` density field
//! (`src/world/gen/density.zig`).
//!
//! Its `Picker` and `fill` now operate on `rosebed_block::block::Block` and
//! `rosebed_chunk::chunk::Chunk` directly, so this module no longer needs a
//! local copy of anything.

pub use rosebed_worldgen::density::{
    CELLS_XZ, CELLS_Y, Field, Picker, SIZE_X, SIZE_Y, SIZE_Z, blend, fill, index,
};
