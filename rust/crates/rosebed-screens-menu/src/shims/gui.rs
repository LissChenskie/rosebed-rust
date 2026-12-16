//! PORT-STUB: minimal stand-in for `src/render/gui.zig`.
//!
//! The layout, UV and text math the menu screens rely on is ported exactly.
//! Everything that needs a live shader, a GPU mesh upload or a texture atlas
//! is reduced to a no-op, and the `gpa` allocator parameter is dropped because
//! Rust meshes own their buffers.

use super::atlas::Uv;
use super::font::{self, Font};
use super::game;
use super::gl;
use super::mesh_builder::MeshBuilder;

pub const GUI_TEXTURE_SIZE: f32 = 256.0;
pub const ICON_SIZE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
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

/// PORT-STUB: the shader handle is a GPU object; only the marker survives.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shader;

/// PORT-STUB: the atlas handle is a GPU object; only the name survives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Texture(pub &'static str);

#[derive(Clone, Copy, Debug, Default)]
pub struct Textures {
    pub terrain: Texture,
    pub gui: Texture,
    pub items: Texture,
    pub dirt: Texture,
    pub achievement: Texture,
}

#[derive(Clone, Copy, Debug)]
pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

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
    gl::disable(gl::DEPTH_TEST);
    gl::enable(gl::BLEND);
    gl::blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

pub fn end_overlay() {
    gl::disable(gl::BLEND);
    gl::enable(gl::DEPTH_TEST);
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
    draw_textured_mesh(&mesh, ui.shader, &ui.textures.dirt);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Dirt,
    Veil,
}

pub fn draw_backdrop(ui: Ui, backdrop: Backdrop) {
    match backdrop {
        Backdrop::Dirt => draw_dirt_background(ui),
        Backdrop::Veil => {
            let mut mesh = MeshBuilder::default();
            append_veil(&mut mesh, ui.res);
            draw_textured_mesh(&mesh, ui.shader, &ui.textures.gui);
        }
    }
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
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x, y, color, res);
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
            font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[c as usize]);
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

pub fn append_text(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    res: Scaled,
) {
    append_text_color(mesh, font, text, x, y, [255, 255, 255, 255], res);
}

pub trait Bindable {
    fn bind(&self);
}

impl Bindable for Texture {
    fn bind(&self) {}
}

impl Bindable for Font {
    fn bind(&self) {}
}

pub fn draw_textured_mesh<T: Bindable>(mesh: &MeshBuilder, _shader: Shader, _texture: &T) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: uploading the mesh and drawing it needs a GL context.
}

pub fn draw_color_mesh(mesh: &MeshBuilder, _shader: Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: uploading the mesh and drawing it needs a GL context.
}

pub fn append_stack_icon(
    _block_mesh: &mut MeshBuilder,
    _item_mesh: &mut MeshBuilder,
    _bar_mesh: &mut MeshBuilder,
    _text_mesh: &mut MeshBuilder,
    _font: &Font,
    _stack: game::inventory::ItemStack,
    _x: f32,
    _y: f32,
    _res: Scaled,
) {
    // PORT-STUB: needs the full block/item icon renderer (`appendBlockIcon3d`,
    // item icons, durability bars and stack counts).
}
