//! PORT-STUB: thin adapter onto the real `rosebed-held-item` crate.
//!
//! The sprite machinery (`sprite_matrix`, `append_sprite`, `SPRITE_SLICES`) is
//! re-exported from `rosebed_held_item::held_item`. `append_block` stays here:
//! the real one takes `rosebed_held_item::shims::block::Block`, a separate
//! 13-variant enum for the held-item crate's own shims, with no conversion from
//! the full `rosebed-block::Block` id space; it also meshes through the
//! held-item crate's shim chunk mesher instead of this crate's.

#![allow(dead_code)]
use rosebed_render_core::item_lighting;
use rosebed_render_core::mesh_builder::MeshBuilder;

#[allow(unused_imports)]
pub use rosebed_held_item::held_item::{
    append_sprite, sprite_matrix, SPRITE_SLICES as sprite_slices,
};

use super::chunk_mesher;
use super::world::Block;

pub fn append_block(mesh: &mut MeshBuilder, id: Block, lit: item_lighting::Lit) {
    for bounds in id.item_render_boxes() {
        chunk_mesher::build_box_cube(
            mesh,
            [0.0, 0.0, 0.0],
            1.0,
            *bounds,
            id.face_textures(),
            id.side_inset(),
            lit,
        );
    }
}
