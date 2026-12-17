//! The `density.zig` seam, forwarded to the real `rosebed-worldgen` port.
//!
//! `rosebed_worldgen::density` is now written against the real
//! `rosebed_chunk::chunk::Chunk` and `rosebed_block::block::Block`, so the
//! constants, `index`, `blend`, `Picker` and `fill` are re-exported from there;
//! nothing is duplicated in this crate.

pub use rosebed_worldgen::density::{
    CELLS_XZ, CELLS_Y, Field, Picker, SIZE_X, SIZE_Y, SIZE_Z, blend, fill, index,
};
