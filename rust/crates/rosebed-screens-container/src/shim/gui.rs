//! PORT-STUB: stands in for `src/render/gui.zig`.
//!
//! The layout math (`scaledResolution`, `toNdc`, `pixelUv`, `origin`-style
//! helpers), the rect/veil mesh emitters and the text-shadow helpers are
//! ported faithfully. What cannot be ported without the GL backend or the
//! block/item render tables is stubbed: `drawTexturedMesh` / `drawColorMesh`
//! only bind the texture, `appendStackIcon` draws the count label and
//! durability bar but not the block/item icon itself, and `Ui` has no
//! allocator field because Rust owns the mesh buffers.
//!
//! `Ui` here is a plain struct with the original's fields: shader, textures,
//! font, mouse position and scaled resolution.

use crate::shim::atlas::{Atlas, Uv};
use crate::shim::font::Font;
use crate::shim::gl;
use crate::shim::mesh_builder::MeshBuilder;
use crate::shim::shader::Shader;
use crate::shim::textures::Textures;
use crate::shim::world;

pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            shader: Shader,
            textures: Textures::default(),
            font: Font::default(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            res: Scaled {
                factor: 1.0,
                ortho_width: 0.0,
                ortho_height: 0.0,
                width: 0.0,
                height: 0.0,
            },
        }
    }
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

pub const ICON_SIZE: f32 = 16.0;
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

pub const VEIL_TOP: [u8; 4] = [16, 16, 16, 192];
pub const VEIL_BOTTOM: [u8; 4] = [16, 16, 16, 208];
pub const OPAQUE_TEXEL: Uv = Uv {
    u0: 201.5 / GUI_TEXTURE_SIZE,
    v0: 65.5 / GUI_TEXTURE_SIZE,
    u1: 201.5 / GUI_TEXTURE_SIZE,
    v1: 65.5 / GUI_TEXTURE_SIZE,
};

pub fn append_veil(mesh: &mut MeshBuilder, res: Scaled) {
    append_gradient_rect(
        mesh,
        0.0,
        0.0,
        res.width,
        res.height,
        OPAQUE_TEXEL,
        VEIL_TOP,
        VEIL_BOTTOM,
        res,
    );
}

pub fn begin_overlay() {
    gl::disable(gl::DEPTH_TEST);
    gl::enable(gl::BLEND);
    gl::blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

pub fn end_overlay() {
    gl::disable(gl::BLEND);
    gl::enable(gl::DEPTH_TEST);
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

pub fn append_text_no_shadow(
    mesh: &mut MeshBuilder,
    font: Font,
    text: &str,
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x, y, color, res);
}

fn append_glyphs(
    mesh: &mut MeshBuilder,
    font: Font,
    text: &str,
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let mut cursor = x;
    for c in text.bytes() {
        append_rect_color(
            mesh,
            cursor,
            y,
            Font::GLYPH_DRAW_SIZE,
            Font::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += font.char_width[c as usize] as f32;
    }
}

pub fn append_text_color(
    mesh: &mut MeshBuilder,
    font: Font,
    text: &str,
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), res);
    append_glyphs(mesh, font, text, x, y, color, res);
}

pub fn append_text(
    mesh: &mut MeshBuilder,
    font: Font,
    text: &str,
    x: f32,
    y: f32,
    res: Scaled,
) {
    append_text_color(mesh, font, text, x, y, [255, 255, 255, 255], res);
}

/// Anything `drawTexturedMesh` can bind: an atlas or the font.
pub trait Bindable {
    fn bind(&self);
}

impl Bindable for Atlas {
    fn bind(&self) {
        Atlas::bind(self);
    }
}

impl Bindable for Font {
    fn bind(&self) {
        Font::bind(self);
    }
}

pub fn draw_textured_mesh<T: Bindable>(mesh: &MeshBuilder, shader: Shader, texture: &T) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: the GpuMesh upload and draw call live in rosebed-render-gl.
    shader.use_();
    texture.bind();
}

pub fn draw_color_mesh(mesh: &MeshBuilder, shader: Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: the GpuMesh upload and draw call live in rosebed-render-gl.
    shader.use_();
}

fn append_durability_bar(
    mesh: &mut MeshBuilder,
    stack: world::Stack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    let wear = stack.meta as f32 / stack.max_damage() as f32;
    let filled = (13.0 - wear * 13.0).round();
    let green: u8 = (255.0 - wear * 255.0).round() as u8;

    let bar_x = x + 2.0;
    let bar_y = y + 13.0;
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        13.0,
        2.0,
        OPAQUE_TEXEL,
        [0, 0, 0, 255],
        res,
    );
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        12.0,
        1.0,
        OPAQUE_TEXEL,
        [(255 - green) / 4, 63, 0, 255],
        res,
    );
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        filled,
        1.0,
        OPAQUE_TEXEL,
        [255 - green, green, 0, 255],
        res,
    );
}

pub fn append_stack_icon(
    _block_mesh: &mut MeshBuilder,
    _item_mesh: &mut MeshBuilder,
    bar_mesh: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: Font,
    stack: world::Stack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    // PORT-STUB: the block icon (flat tile or 3D isometric cube) needs
    // `world.block`'s texture tables, and the item icon needs `world.item`'s
    // icon table; neither is ported here.

    if stack.count > 1 {
        let label = format!("{}", stack.count);
        let label_width = font.string_width(&label) as f32;
        append_text(text_mesh, font, &label, x + 17.0 - label_width, y + 9.0, res);
    }

    if stack.is_damaged() {
        append_durability_bar(bar_mesh, stack, x, y, res);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_color_matches_render_strings_rgb_fcfcfc_shifted_by_two() {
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
            // The Zig test builds the channels from `case.rgb >> 16` first, so
            // the array is red, green, blue - not little-endian bytes.
            let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
            let got = shadow_color(color);
            assert_eq!((packed_shadow >> 16) as u8, got[0]);
            assert_eq!((packed_shadow >> 8) as u8, got[1]);
            assert_eq!(packed_shadow as u8, got[2]);
            assert_eq!(want, [got[0], got[1], got[2]]);
            assert_eq!(255, got[3]);
        }
    }

    #[test]
    fn scaled_resolution_stops_at_the_320x240_floor() {
        let res = scaled_resolution(640.0, 480.0, 1000.0);
        assert_eq!(2.0, res.factor);
        assert_eq!(320.0, res.ortho_width);
        assert_eq!(240.0, res.ortho_height);
        assert_eq!(320.0, res.width);
        assert_eq!(240.0, res.height);

        let tiny = scaled_resolution(300.0, 200.0, 1000.0);
        assert_eq!(1.0, tiny.factor);
    }

    #[test]
    fn to_ndc_maps_the_screen_corners_to_the_clip_square() {
        let res = scaled_resolution(640.0, 480.0, 1000.0);
        assert_eq!([-1.0, 1.0], to_ndc(0.0, 0.0, res));
        assert_eq!([1.0, -1.0], to_ndc(res.ortho_width, res.ortho_height, res));
    }

    #[test]
    fn a_rect_becomes_one_quad_with_the_uv_corners() {
        let res = scaled_resolution(640.0, 480.0, 1000.0);
        let uv = Uv {
            u0: 0.1,
            v0: 0.2,
            u1: 0.3,
            v1: 0.4,
        };
        let mut mesh = MeshBuilder::default();
        append_rect(&mut mesh, 10.0, 20.0, 5.0, 6.0, uv, res);
        assert_eq!(4, mesh.vertices.len());
        assert_eq!(6, mesh.indices.len());
        assert_eq!([uv.u0, uv.v0], [mesh.vertices[0].u, mesh.vertices[0].v]);
        assert_eq!([uv.u1, uv.v0], [mesh.vertices[1].u, mesh.vertices[1].v]);
        assert_eq!([uv.u1, uv.v1], [mesh.vertices[2].u, mesh.vertices[2].v]);
        assert_eq!([uv.u0, uv.v1], [mesh.vertices[3].u, mesh.vertices[3].v]);
    }

    #[test]
    fn the_veil_spans_the_scaled_screen_with_a_vertical_gradient() {
        let res = scaled_resolution(640.0, 480.0, 1000.0);
        let mut mesh = MeshBuilder::default();
        append_veil(&mut mesh, res);
        assert_eq!(4, mesh.vertices.len());
        assert_eq!(VEIL_TOP, mesh.vertices[0].color);
        assert_eq!(VEIL_TOP, mesh.vertices[1].color);
        assert_eq!(VEIL_BOTTOM, mesh.vertices[2].color);
        assert_eq!(VEIL_BOTTOM, mesh.vertices[3].color);
    }

    #[test]
    fn pixel_uv_divides_each_edge_by_the_texture_size() {
        let uv = pixel_uv(8.0, 18.0, 176.0, 166.0, 256.0, 256.0);
        assert_eq!(8.0 / 256.0, uv.u0);
        assert_eq!(18.0 / 256.0, uv.v0);
        assert_eq!(184.0 / 256.0, uv.u1);
        assert_eq!(184.0 / 256.0, uv.v1);
    }

    #[test]
    fn glyph_uv_walks_the_sixteen_column_font_sheet() {
        let a = Font::glyph_uv(b'A');
        assert_eq!(1.0 * 8.0 / 128.0, a.u0);
        assert_eq!(4.0 * 8.0 / 128.0, a.v0);
        let q = Font::glyph_uv(b'Q');
        assert_eq!(1.0 * 8.0 / 128.0, q.u0);
        assert_eq!(5.0 * 8.0 / 128.0, q.v0);
    }

    #[test]
    fn tile_uv_maps_a_tile_index_to_its_sixteenth_of_the_atlas() {
        let uv = crate::shim::atlas::tile_uv(17);
        assert_eq!(1.0 / 16.0, uv.u0);
        assert_eq!(1.0 / 16.0, uv.v0);
        assert_eq!(2.0 / 16.0, uv.u1);
        assert_eq!(2.0 / 16.0, uv.v1);
    }
}
