//! PORT-STUB: minimal extraction of `src/render/gui.zig` covering exactly what
//! these five screens use.
//!
//! The allocator parameter of every mesh helper is dropped:
//! `rosebed_render_core::mesh_builder::MeshBuilder` owns its buffers. GL calls
//! go through [`gl::Gl`]; `GpuMesh` upload/draw and the shader uniform plumbing
//! are not ported, so [`Shader`]'s setters are no-ops.

#![allow(non_upper_case_globals)]

use rosebed_render_core::mesh_builder::MeshBuilder;

use super::atlas::{Atlas, Uv};
use super::font::{self, Font};
use super::gl::{self, Gl};
use super::shader::{Shader, Uniform};

/// `gui.Scaled`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scaled {
    pub factor: f32,
    pub ortho_width: f32,
    pub ortho_height: f32,
    pub width: f32,
    pub height: f32,
}

/// `gui.Ui`, minus the allocator (Rust collections own their memory).
#[derive(Clone, Copy, Debug)]
pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

/// PORT-STUB: `Textures` from `src/render/Textures.zig`, reduced to the
/// atlases these screens sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Textures {
    pub gui: Atlas,
    pub dirt: Atlas,
    pub sign: Atlas,
    pub mojang: Atlas,
}

/// `gui.gui_texture_size`.
pub const gui_texture_size: f32 = 256.0;

/// `gui.veil_top`.
pub const veil_top: [u8; 4] = [16, 16, 16, 192];
/// `gui.veil_bottom`.
pub const veil_bottom: [u8; 4] = [16, 16, 16, 208];
/// `gui.opaque_texel`.
pub const opaque_texel: Uv = Uv {
    u0: 201.5 / gui_texture_size,
    v0: 65.5 / gui_texture_size,
    u1: 201.5 / gui_texture_size,
    v1: 65.5 / gui_texture_size,
};

const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// `gui.toNdc`.
pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

/// `gui.appendRectColor`.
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

/// `gui.appendRect`.
pub fn append_rect(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    res: Scaled,
) {
    append_rect_color(mesh, x, y, w, h, uv, [255, 255, 255, 255], res);
}

/// `gui.appendGradientRect`.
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

/// `gui.appendVeil`.
pub fn append_veil(mesh: &mut MeshBuilder, res: Scaled) {
    append_gradient_rect(
        mesh,
        0.0,
        0.0,
        res.width,
        res.height,
        opaque_texel,
        veil_top,
        veil_bottom,
        res,
    );
}

/// `gui.dirt_tile_scale`.
const dirt_tile_scale: f32 = 32.0;
/// `gui.dirt_tint`.
const dirt_tint: [u8; 4] = [64, 64, 64, 255];

/// `gui.appendDirt`.
pub fn append_dirt(mesh: &mut MeshBuilder, res: Scaled) {
    let uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: res.width / dirt_tile_scale,
        v1: res.height / dirt_tile_scale,
    };
    append_rect_color(mesh, 0.0, 0.0, res.width, res.height, uv, dirt_tint, res);
}

/// `gui.beginOverlay`.
pub fn begin_overlay(gl: &mut dyn Gl) {
    gl.disable(gl::DEPTH_TEST);
    gl.enable(gl::BLEND);
    gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

/// `gui.endOverlay`.
pub fn end_overlay(gl: &mut dyn Gl) {
    gl.disable(gl::BLEND);
    gl.enable(gl::DEPTH_TEST);
}

/// `gui.appendCenteredText`.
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
            font::glyph_draw_size,
            font::glyph_draw_size,
            font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[c as usize]);
    }
}

/// `gui.appendTextColor`.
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

/// `gui.pixelUv`.
pub fn pixel_uv(x: f32, y: f32, w: f32, h: f32, tex_w: f32, tex_h: f32) -> Uv {
    Uv {
        u0: x / tex_w,
        v0: y / tex_h,
        u1: (x + w) / tex_w,
        v1: (y + h) / tex_h,
    }
}

/// `gui.shadowColor`.
pub fn shadow_color(color: [u8; 4]) -> [u8; 4] {
    [
        (color[0] & 0xFC) >> 2,
        (color[1] & 0xFC) >> 2,
        (color[2] & 0xFC) >> 2,
        color[3],
    ]
}

/// `gui.drawDirtBackground`.
pub fn draw_dirt_background(gl: &mut dyn Gl, ui: Ui) {
    let mut mesh = MeshBuilder::default();
    append_dirt(&mut mesh, ui.res);
    draw_textured_mesh(gl, &mesh, ui.shader, &ui.textures.dirt);
}

/// `gui.Backdrop`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Dirt,
    Veil,
}

/// `gui.drawBackdrop`.
pub fn draw_backdrop(gl: &mut dyn Gl, ui: Ui, backdrop: Backdrop) {
    match backdrop {
        Backdrop::Dirt => draw_dirt_background(gl, ui),
        Backdrop::Veil => {
            let mut mesh = MeshBuilder::default();
            append_veil(&mut mesh, ui.res);
            draw_textured_mesh(gl, &mesh, ui.shader, &ui.textures.gui);
        }
    }
}

/// PORT-STUB: the `anytype` texture of `gui.drawTexturedMesh`: anything with a
/// `bind` method, namely [`Atlas`] and [`Font`].
pub trait Texture {
    fn bind(&self, gl: &mut dyn Gl);
}

impl Texture for Atlas {
    fn bind(&self, gl: &mut dyn Gl) {
        Atlas::bind(self, gl);
    }
}

impl Texture for Font {
    fn bind(&self, gl: &mut dyn Gl) {
        Font::bind(self, gl);
    }
}

/// `gui.drawTexturedMesh`.
///
/// PORT-STUB: `GpuMesh.upload`/`draw` are not ported, so the mesh is not
/// uploaded; the shader uniform calls and GL state changes are kept.
pub fn draw_textured_mesh(
    gl: &mut dyn Gl,
    mesh: &MeshBuilder,
    shader: Shader,
    texture: &dyn Texture,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    shader.use_program();
    gl.active_texture(gl::TEXTURE0);
    texture.bind(gl);
    shader.set_int(Uniform::UAtlas, 0);
    shader.set_int(Uniform::UFogEnabled, 0);
    shader.set_int(Uniform::UAlphaTest, 1);
    shader.set_int(Uniform::UTextured, 1);
    shader.set_vec4(Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(Uniform::UViewProj, IDENTITY);
}

/// `gui.drawColorMesh`.
///
/// PORT-STUB: `GpuMesh.upload`/`draw` are not ported, so the mesh is not
/// uploaded; the shader uniform calls are kept.
pub fn draw_color_mesh(mesh: &MeshBuilder, shader: Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    shader.use_program();
    shader.set_int(Uniform::UFogEnabled, 0);
    shader.set_int(Uniform::UAlphaTest, 0);
    shader.set_int(Uniform::UTextured, 0);
    shader.set_vec4(Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(Uniform::UViewProj, IDENTITY);
}

#[cfg(test)]
mod tests {
    use super::*;

    const RES: Scaled = Scaled {
        factor: 1.0,
        ortho_width: 320.0,
        ortho_height: 240.0,
        width: 320.0,
        height: 240.0,
    };

    #[test]
    fn to_ndc_maps_gui_pixels_to_clip_space_with_y_flipped() {
        assert_eq!([-1.0, 1.0], to_ndc(0.0, 0.0, RES));
        assert_eq!([1.0, -1.0], to_ndc(320.0, 240.0, RES));
        assert_eq!([0.0, 0.0], to_ndc(160.0, 120.0, RES));
    }

    #[test]
    fn shadow_color_matches_render_strings_rgb_shift() {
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
            assert_eq!(255, got[3]);
        }
    }
}
