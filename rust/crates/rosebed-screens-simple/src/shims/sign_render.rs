//! PORT-STUB: minimal `sign_render` shim, extracted from
//! `src/render/sign_render.zig`.
//!
//! `block_angle` is pure and ported exactly. The board and text mesh builders
//! need `mob_model`, `item_lighting` shading and the sign textures, none of
//! which are ported here, so they keep their signatures and append nothing.

use rosebed_render_core::mesh_builder::MeshBuilder;

use super::font::Font;
use super::world::Block;
use super::world::sign::Sign;

/// `sign_render.blockAngle`.
pub fn block_angle(id: Block, metadata: u8) -> f32 {
    if id == Block::SignPost {
        return ((u32::from(metadata) * 360) as f32) / 16.0;
    }
    match metadata {
        2 => 180.0,
        4 => 90.0,
        5 => -90.0,
        _ => 0.0,
    }
}

/// `sign_render.appendBoardAt`.
///
/// PORT-STUB: the board is drawn from `mob_model.appendBox` with
/// `item_lighting` shading and the sign atlas; those crates are not ported.
pub fn append_board_at(
    _mesh: &mut MeshBuilder,
    _brightness: f32,
    _id: Block,
    _metadata: u8,
    _x: f32,
    _y: f32,
    _z: f32,
) {
}

/// `sign_render.appendTextAt`.
///
/// PORT-STUB: the glyph quads are placed through the sign `Pose` and
/// `Font.glyphUv`; the pose model is not ported.
pub fn append_text_at(
    _mesh: &mut MeshBuilder,
    _font: &Font,
    _id: Block,
    _metadata: u8,
    _x: f32,
    _y: f32,
    _z: f32,
    _state: Sign,
    _highlighted_line: Option<usize>,
) {
}
