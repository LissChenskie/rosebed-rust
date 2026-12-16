//! PORT-STUB: stands in for `src/render/held_item.zig`.
//!
//! `spriteMatrix`, `appendBlock` and `appendSprite` are copied from the
//! original; the rest of the held-item pose machinery is omitted.

#![allow(dead_code)]
use rosebed_core::math::Mat4;
use rosebed_render_core::item_lighting;
use rosebed_render_core::mesh_builder::MeshBuilder;

use super::chunk_mesher;
use super::world::Block;

const degrees: f32 = std::f32::consts::PI / 180.0;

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

pub const sprite_thickness: f32 = 1.0 / 16.0;
pub const sprite_slices: u32 = 16;
const atlas_size: f32 = 256.0;
const texel_bias: f32 = 0.001953125;

pub fn sprite_matrix() -> Mat4 {
    Mat4::translation(0.0, -0.3, 0.0)
        .mul(Mat4::scale(1.5, 1.5, 1.5))
        .mul(Mat4::rotation_y(50.0 * degrees))
        .mul(Mat4::rotation_z(335.0 * degrees))
        .mul(Mat4::translation(-15.0 / 16.0, -1.0 / 16.0, 0.0))
}

pub fn append_sprite(mesh: &mut MeshBuilder, tile: u8, lit: item_lighting::Lit) {
    let front_color = item_lighting::face_color(lit, [0.0, 0.0, 1.0]);
    let back_color = item_lighting::face_color(lit, [0.0, 0.0, -1.0]);
    let left_color = item_lighting::face_color(lit, [-1.0, 0.0, 0.0]);
    let right_color = item_lighting::face_color(lit, [1.0, 0.0, 0.0]);
    let top_color = item_lighting::face_color(lit, [0.0, 1.0, 0.0]);
    let bottom_color = item_lighting::face_color(lit, [0.0, -1.0, 0.0]);
    let back = -sprite_thickness;

    let column: f32 = ((tile % 16) as u32 * 16) as f32;
    let row: f32 = ((tile / 16) as u32 * 16) as f32;
    let left = column / atlas_size;
    let right = (column + 15.99) / atlas_size;
    let top = row / atlas_size;
    let bottom = (row + 15.99) / atlas_size;

    mesh.quad(
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
        [[right, bottom], [left, bottom], [left, top], [right, top]],
        front_color,
    );

    mesh.quad(
        [[0.0, 1.0, back], [1.0, 1.0, back], [1.0, 0.0, back], [0.0, 0.0, back]],
        [[right, top], [left, top], [left, bottom], [right, bottom]],
        back_color,
    );

    for slice in 0..sprite_slices {
        let along: f32 = slice as f32 / 16.0;
        let u = right + (left - right) * along - texel_bias;
        let v = bottom + (top - bottom) * along - texel_bias;
        let near = along;
        let far = along + 1.0 / 16.0;

        mesh.quad(
            [[near, 0.0, back], [near, 0.0, 0.0], [near, 1.0, 0.0], [near, 1.0, back]],
            [[u, bottom], [u, bottom], [u, top], [u, top]],
            left_color,
        );

        mesh.quad(
            [[far, 1.0, back], [far, 1.0, 0.0], [far, 0.0, 0.0], [far, 0.0, back]],
            [[u, top], [u, top], [u, bottom], [u, bottom]],
            right_color,
        );

        mesh.quad(
            [[0.0, far, 0.0], [1.0, far, 0.0], [1.0, far, back], [0.0, far, back]],
            [[right, v], [left, v], [left, v], [right, v]],
            top_color,
        );

        mesh.quad(
            [[1.0, near, 0.0], [0.0, near, 0.0], [0.0, near, back], [1.0, near, back]],
            [[left, v], [right, v], [right, v], [left, v]],
            bottom_color,
        );
    }
}

pub enum Held {
    Block,
    Sprite,
}

/// PORT-STUB: stack classification is not ported.
pub fn turns_around_in_hand(_stack: Option<super::game::ItemStack>) -> bool {
    false
}

/// PORT-STUB: stack classification is not ported.
pub fn held_shape(_stack: Option<super::game::ItemStack>) -> Option<Held> {
    None
}
