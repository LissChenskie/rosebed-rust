//! The real `rosebed-held-item` render helpers.
//!
//! `append_block`, `append_sprite`, `sprite_matrix` and `SPRITE_SLICES` are
//! re-exported from `rosebed_held_item::held_item`. Its `append_block` takes
//! the real `rosebed-block::Block` id space and meshes through
//! `rosebed-chunk-mesher`, so there is nothing left to adapt here.

#![allow(dead_code)]

#[allow(unused_imports)]
pub use rosebed_held_item::held_item::{
    append_block, append_sprite, sprite_matrix, SPRITE_SLICES as sprite_slices,
};
