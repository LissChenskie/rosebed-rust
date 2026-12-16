//! PORT-STUB: stands in for `src/render/mob_model.zig`.
//!
//! Only the box-meshing surface the held arm and the sign board use is
//! extracted: `Box`, a texture-size `Model`, the biped model's texture size,
//! and `appendBox` with its six-face table. The animal/player models and their
//! posing stay in the real file.

use rosebed_render_core::item_lighting::{Lit, face_color};
use rosebed_render_core::mesh_builder::MeshBuilder;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub tex_u: f32,
    pub tex_v: f32,
    pub inflate: f32,
    pub mirror: bool,
}

impl Default for Box {
    fn default() -> Self {
        Box {
            origin: [0.0; 3],
            size: [0.0; 3],
            tex_u: 0.0,
            tex_v: 0.0,
            inflate: 0.0,
            mirror: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    pub texture_width: f32,
    pub texture_height: f32,
}

pub static BIPED: Model = Model {
    texture_width: 64.0,
    texture_height: 32.0,
};

struct FaceSpec {
    corners: [[f32; 3]; 4],
    rect: [f32; 4],
    normal: [f32; 3],
}

fn face_specs(box_: Box) -> [FaceSpec; 6] {
    let w = box_.size[0];
    let h = box_.size[1];
    let d = box_.size[2];
    let mut x1 = box_.origin[0] - box_.inflate;
    let y1 = box_.origin[1] - box_.inflate;
    let z1 = box_.origin[2] - box_.inflate;
    let mut x2 = box_.origin[0] + w + box_.inflate;
    if box_.mirror {
        std::mem::swap(&mut x1, &mut x2);
    }
    let y2 = box_.origin[1] + h + box_.inflate;
    let z2 = box_.origin[2] + d + box_.inflate;
    let tu = box_.tex_u;
    let tv = box_.tex_v;
    let mx: f32 = if box_.mirror { -1.0 } else { 1.0 };

    [
        FaceSpec {
            corners: [[x2, y1, z2], [x2, y1, z1], [x2, y2, z1], [x2, y2, z2]],
            rect: [tu + d + w, tv + d, tu + 2.0 * d + w, tv + d + h],
            normal: [mx, 0.0, 0.0],
        },
        FaceSpec {
            corners: [[x1, y1, z1], [x1, y1, z2], [x1, y2, z2], [x1, y2, z1]],
            rect: [tu, tv + d, tu + d, tv + d + h],
            normal: [-mx, 0.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y1, z2], [x1, y1, z2], [x1, y1, z1], [x2, y1, z1]],
            rect: [tu + d, tv, tu + d + w, tv + d],
            normal: [0.0, -1.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y2, z1], [x1, y2, z1], [x1, y2, z2], [x2, y2, z2]],
            rect: [tu + d + w, tv, tu + 2.0 * w + d, tv + d],
            normal: [0.0, 1.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y1, z1], [x1, y1, z1], [x1, y2, z1], [x2, y2, z1]],
            rect: [tu + d, tv + d, tu + d + w, tv + d + h],
            normal: [0.0, 0.0, -1.0],
        },
        FaceSpec {
            corners: [[x1, y1, z2], [x2, y1, z2], [x2, y2, z2], [x1, y2, z2]],
            rect: [tu + 2.0 * d + w, tv + d, tu + 2.0 * d + 2.0 * w, tv + d + h],
            normal: [0.0, 0.0, 1.0],
        },
    ]
}

pub fn append_box(
    mesh: &mut MeshBuilder,
    box_: Box,
    pivot: [f32; 3],
    scale: f32,
    tex_width: f32,
    tex_height: f32,
    lit: Lit,
) {
    for face in face_specs(box_) {
        let mut positions = [[0.0f32; 3]; 4];
        for (i, c) in face.corners.iter().enumerate() {
            positions[i] = [
                (c[0] + pivot[0]) * scale,
                (c[1] + pivot[1]) * scale,
                (c[2] + pivot[2]) * scale,
            ];
        }
        let mut uvs = [
            [face.rect[2] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[3] / tex_height],
            [face.rect[2] / tex_width, face.rect[3] / tex_height],
        ];
        if box_.mirror {
            positions.reverse();
            uvs.reverse();
        }
        mesh.quad(positions, uvs, face_color(lit, face.normal));
    }
}
