//! PORT-STUB: minimal local stand-in for `src/render/gui.zig`.
//!
//! Extracted: the scaled resolution, the mesh helpers the four ported screens
//! call, and the overlay/draw entry points. The GL calls are sinks - this
//! crate builds the same meshes but has no renderer to upload them to.

use crate::shims::atlas::{Atlas, Uv};
use crate::shims::font::{self, Font};
use crate::shims::mesh_builder::MeshBuilder;
use crate::shims::shader::Shader;
use crate::shims::textures::Textures;

/// PORT-STUB: `gui.Ui` without the allocator (`gpa`): Rust collections own
/// their memory, so the ported functions take no `std.mem.Allocator`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scaled {
    pub factor: f32,
    pub ortho_width: f32,
    pub ortho_height: f32,
    pub width: f32,
    pub height: f32,
}

pub fn scaled_resolution(pixel_width: f32, pixel_height: f32, scale_limit: f32) -> Scaled {
    let mut factor: f32 = 1.0;
    while factor < scale_limit
        && (pixel_width / (factor + 1.0)).floor() >= 320.0
        && (pixel_height / (factor + 1.0)).floor() >= 240.0
    {
        factor += 1.0;
    }

    let ortho_width = pixel_width / factor;
    let ortho_height = pixel_height / factor;
    Scaled {
        factor,
        ortho_width,
        ortho_height,
        width: ortho_width.ceil(),
        height: ortho_height.ceil(),
    }
}

pub const GUI_TEXTURE_SIZE: f32 = 256.0;

pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

pub fn append_rect_color(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    color: [u8; 4],
    res: Scaled,
) {
    let tl = to_ndc(x, y, res);
    let tr = to_ndc(x + w, y, res);
    let br = to_ndc(x + w, y + h, res);
    let bl = to_ndc(x, y + h, res);
    mesh.quad(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        [
            [uv.u0, uv.v0],
            [uv.u1, uv.v0],
            [uv.u1, uv.v1],
            [uv.u0, uv.v1],
        ],
        color,
    );
}

pub fn append_rect(mesh: &mut MeshBuilder, x: f32, y: f32, w: f32, h: f32, uv: Uv, res: Scaled) {
    append_rect_color(mesh, x, y, w, h, uv, [255, 255, 255, 255], res);
}

pub fn append_gradient_rect(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    top: [u8; 4],
    bottom: [u8; 4],
    res: Scaled,
) {
    let tl = to_ndc(x, y, res);
    let tr = to_ndc(x + w, y, res);
    let br = to_ndc(x + w, y + h, res);
    let bl = to_ndc(x, y + h, res);
    mesh.quad_shaded(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        [
            [uv.u0, uv.v0],
            [uv.u1, uv.v0],
            [uv.u1, uv.v1],
            [uv.u0, uv.v1],
        ],
        [top, top, bottom, bottom],
    );
}

pub const OPAQUE_TEXEL: Uv = Uv {
    u0: 201.5 / GUI_TEXTURE_SIZE,
    v0: 65.5 / GUI_TEXTURE_SIZE,
    u1: 201.5 / GUI_TEXTURE_SIZE,
    v1: 65.5 / GUI_TEXTURE_SIZE,
};

const DIRT_TILE_SCALE: f32 = 32.0;
const DIRT_TINT: [u8; 4] = [64, 64, 64, 255];

pub fn append_dirt(mesh: &mut MeshBuilder, res: Scaled) {
    let uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: res.width / DIRT_TILE_SCALE,
        v1: res.height / DIRT_TILE_SCALE,
    };
    append_rect_color(mesh, 0.0, 0.0, res.width, res.height, uv, DIRT_TINT, res);
}

pub fn begin_overlay() {
    // PORT-STUB: gl.Disable(DEPTH_TEST); gl.Enable(BLEND);
    // gl.BlendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA) belong to the GL layer.
}

pub fn end_overlay() {
    // PORT-STUB: gl.Disable(BLEND); gl.Enable(DEPTH_TEST) belong to the GL
    // layer.
}

/// PORT-STUB: what `drawTexturedMesh` can bind. The real textures are GL
/// objects; here binding is a sink.
pub trait Texture {
    fn bind(&self);
}

impl Texture for Atlas {
    fn bind(&self) {}
}

impl Texture for Font {
    fn bind(&self) {}
}

pub fn append_centered_text(
    mesh: &mut MeshBuilder,
    font: &Font,
    line: &[u8],
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let width = font.string_width(line) as f32;
    append_text_color(
        mesh,
        font,
        line,
        (res.width / 2.0).floor() - (width / 2.0).floor(),
        y,
        color,
        res,
    );
}

pub fn draw_dirt_background(ui: Ui) {
    let mut mesh = MeshBuilder::default();
    append_dirt(&mut mesh, ui.res);
    draw_textured_mesh(&mesh, ui.shader, ui.textures.dirt);
    mesh.deinit();
}

pub fn draw_edge_bands(ui: Ui, list_top: f32, list_bottom: f32) {
    let mut mesh = MeshBuilder::default();
    let top_uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: list_top / DIRT_TILE_SCALE,
    };
    append_rect_color(
        &mut mesh,
        0.0,
        0.0,
        ui.res.width,
        list_top,
        top_uv,
        DIRT_TINT,
        ui.res,
    );
    let bottom_uv = Uv {
        u0: 0.0,
        v0: list_bottom / DIRT_TILE_SCALE,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: ui.res.height / DIRT_TILE_SCALE,
    };
    append_rect_color(
        &mut mesh,
        0.0,
        list_bottom,
        ui.res.width,
        ui.res.height - list_bottom,
        bottom_uv,
        DIRT_TINT,
        ui.res,
    );
    draw_textured_mesh(&mesh, ui.shader, ui.textures.dirt);
    mesh.deinit();
}

const EDGE_SHADOW_DARK: [u8; 4] = [0, 0, 0, 255];
const EDGE_SHADOW_CLEAR: [u8; 4] = [0, 0, 0, 0];

pub fn append_edge_shadows(
    mesh: &mut MeshBuilder,
    res: Scaled,
    list_top: f32,
    list_bottom: f32,
    height: f32,
) {
    append_gradient_rect(
        mesh,
        0.0,
        list_top,
        res.width,
        height,
        OPAQUE_TEXEL,
        EDGE_SHADOW_DARK,
        EDGE_SHADOW_CLEAR,
        res,
    );
    append_gradient_rect(
        mesh,
        0.0,
        list_bottom - height,
        res.width,
        height,
        OPAQUE_TEXEL,
        EDGE_SHADOW_CLEAR,
        EDGE_SHADOW_DARK,
        res,
    );
}

pub fn pixel_uv(x: f32, y: f32, w: f32, h: f32, tex_w: f32, tex_h: f32) -> Uv {
    Uv {
        u0: x / tex_w,
        v0: y / tex_h,
        u1: (x + w) / tex_w,
        v1: (y + h) / tex_h,
    }
}

pub fn shadow_color(color: [u8; 4]) -> [u8; 4] {
    [
        (color[0] & 0xFC) >> 2,
        (color[1] & 0xFC) >> 2,
        (color[2] & 0xFC) >> 2,
        color[3],
    ]
}

fn append_glyphs(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let mut cursor = x;
    for &c in text {
        append_rect_color(
            mesh,
            cursor,
            y,
            font::GLYPH_DRAW_SIZE,
            font::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[usize::from(c)]);
    }
}

pub fn append_text_color(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), res);
    append_glyphs(mesh, font, text, x, y, color, res);
}

pub fn draw_textured_mesh<T: Texture>(mesh: &MeshBuilder, _shader: Shader, _texture: T) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: upload the mesh to the GPU and draw it with the shader and
    // texture bound. Neither the GL layer nor the shader is ported here.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_color_matches_render_strings_rgb_and_0xfcfcfc_shifted_right_by_2() {
        let cases: [(u32, [u8; 3]); 6] = [
            (16776960, [63, 63, 0]),
            (16777215, [63, 63, 63]),
            (14737632, [56, 56, 56]),
            (16777120, [63, 63, 40]),
            (10526880, [40, 40, 40]),
            (5263440, [20, 20, 20]),
        ];
        for (rgb, want) in cases {
            let packed_shadow = (rgb & 16579836) >> 2;
            let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
            let got = shadow_color(color);
            assert_eq!((packed_shadow >> 16) as u8, got[0]);
            assert_eq!((packed_shadow >> 8) as u8, got[1]);
            assert_eq!(packed_shadow as u8, got[2]);
            assert_eq!(want, [got[0], got[1], got[2]]);
            assert_eq!(255u8, got[3]);
        }
    }
}
