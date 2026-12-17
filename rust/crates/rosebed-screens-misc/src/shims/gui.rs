// PORT-STUB: mirrors `rosebed_gui::gui` (port of `src/render/gui.zig`) with the
// same signatures, but `rosebed-gui` cannot be depended on yet: it does not
// compile in the workspace because `rosebed-gui::gui::cropped_uv` constructs
// `rosebed_chunk_mesher::shims::world::Bounds`, which the chunk-mesher
// consolidation removed. That cannot be fixed from this crate. The GL half
// (overlay state, shader uniforms, texture binds) is a no-op here; the pure
// layout and mesh helpers are the extracted Zig code, now over the real
// `rosebed-font`, `rosebed-atlas` and `rosebed-inventory` types.

use rosebed_atlas::atlas::{Atlas, Uv};
use rosebed_font::font::Font;
use rosebed_gl::Gl;
use rosebed_inventory::inventory::ItemStack;
use rosebed_render_core::mesh_builder::MeshBuilder;

pub const ICON_SIZE: f32 = 16.0;
pub const GUI_TEXTURE_SIZE: f32 = 256.0;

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

pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

/// Opaque stand-in for a bound GL texture handle (`Textures` entry).
#[derive(Clone, Copy, Debug, Default)]
pub struct Texture;

/// Stand-in for `render.Shader` (ported in rosebed-render-gl).
#[derive(Clone, Copy, Debug, Default)]
pub struct Shader;

/// `Textures`: the atlas handles the screens draw with.
#[derive(Clone, Copy, Debug)]
pub struct Textures {
    pub terrain: Texture,
    pub gui: Texture,
    pub items: Texture,
    pub slot: Texture,
    pub dirt: Texture,
    pub logo: Texture,
}

/// What `draw_textured_mesh`'s `texture: anytype` needs: anything that binds.
pub trait Bind {
    fn bind(&self);
}

impl Bind for Texture {
    fn bind(&self) {}
}

impl Bind for Atlas {
    fn bind(&self) {}
}

impl Bind for Font {
    fn bind(&self) {}
}

/// `gui.Ui`, without the allocator.
#[derive(Clone, Copy, Debug)]
pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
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

#[allow(clippy::too_many_arguments)]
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

pub fn begin_overlay(_gl: &mut dyn Gl) {
    // The GL half is a no-op until the renderer is wired in.
}

pub fn end_overlay(_gl: &mut dyn Gl) {
    // The GL half is a no-op until the renderer is wired in.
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

pub fn draw_dirt_background(_gl: &mut dyn Gl, ui: Ui) {
    let mut mesh = MeshBuilder::default();
    append_dirt(&mut mesh, ui.res);
    draw_textured_mesh(_gl, &mesh, &ui.shader, &ui.textures.dirt);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Dirt,
    Veil,
}

pub fn draw_backdrop(gl: &mut dyn Gl, ui: Ui, backdrop: Backdrop) {
    match backdrop {
        Backdrop::Dirt => draw_dirt_background(gl, ui),
        Backdrop::Veil => {
            let mut mesh = MeshBuilder::default();
            append_veil(&mut mesh, ui.res);
            draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.gui);
        }
    }
}

pub fn draw_edge_bands(gl: &mut dyn Gl, ui: Ui, list_top: f32, list_bottom: f32) {
    let mut mesh = MeshBuilder::default();
    let top_uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: list_top / DIRT_TILE_SCALE,
    };
    append_rect_color(&mut mesh, 0.0, 0.0, ui.res.width, list_top, top_uv, DIRT_TINT, ui.res);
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
    draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.dirt);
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
            Font::GLYPH_DRAW_SIZE,
            Font::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[usize::from(c)]);
    }
}

#[allow(clippy::too_many_arguments)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
}

impl Transform {
    fn map(self, px: f32, py: f32) -> [f32; 2] {
        let cos = self.rotation.cos();
        let sin = self.rotation.sin();
        let sx = px * self.scale;
        let sy = py * self.scale;
        [
            self.x + sx * cos - sy * sin,
            self.y + sx * sin + sy * cos,
        ]
    }
}

#[allow(clippy::too_many_arguments)]
fn append_glyphs_transformed(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    transform: Transform,
    res: Scaled,
) {
    let g = Font::GLYPH_DRAW_SIZE;
    let mut cursor = x;
    for &c in text {
        let uv = Font::glyph_uv(c);
        let tl = transform.map(cursor, y);
        let tr = transform.map(cursor + g, y);
        let br = transform.map(cursor + g, y + g);
        let bl = transform.map(cursor, y + g);
        let p0 = to_ndc(tl[0], tl[1], res);
        let p1 = to_ndc(tr[0], tr[1], res);
        let p2 = to_ndc(br[0], br[1], res);
        let p3 = to_ndc(bl[0], bl[1], res);
        mesh.quad(
            [
                [p0[0], p0[1], 0.0],
                [p1[0], p1[1], 0.0],
                [p2[0], p2[1], 0.0],
                [p3[0], p3[1], 0.0],
            ],
            [
                [uv.u0, uv.v0],
                [uv.u1, uv.v0],
                [uv.u1, uv.v1],
                [uv.u0, uv.v1],
            ],
            color,
        );
        cursor += f32::from(font.char_width[usize::from(c)]);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn append_text_transformed(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    transform: Transform,
    res: Scaled,
) {
    append_glyphs_transformed(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), transform, res);
    append_glyphs_transformed(mesh, font, text, x, y, color, transform, res);
}

pub fn draw_textured_mesh<B: Bind>(
    _gl: &mut dyn Gl,
    mesh: &MeshBuilder,
    _shader: &Shader,
    texture: &B,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    texture.bind();
    // GpuMesh upload, shader uniforms and the GL draw call stay in the real
    // renderer.
}

pub fn draw_color_mesh(_gl: &mut dyn Gl, mesh: &MeshBuilder, _shader: &Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    // GpuMesh upload, shader uniforms and the GL draw call stay in the real
    // renderer.
}

#[allow(clippy::too_many_arguments)]
pub fn append_stack_icon(
    _block_mesh: &mut MeshBuilder,
    _item_mesh: &mut MeshBuilder,
    _bar_mesh: &mut MeshBuilder,
    _text_mesh: &mut MeshBuilder,
    _font: &Font,
    _stack: ItemStack,
    _x: f32,
    _y: f32,
    _res: Scaled,
) {
    // The real `rosebed-gui` draws the block/item icon; this adapter only
    // needs the signature until the gui crate builds.
}

#[cfg(test)]
mod tests {
    use super::*;

    // Carried over from `src/render/gui.zig`.
    #[test]
    fn shadow_color_matches_render_strings_rgb_mask_shifted() {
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
            let color: [u8; 4] = [
                (rgb >> 16) as u8,
                (rgb >> 8) as u8,
                rgb as u8,
                255,
            ];
            let got = shadow_color(color);
            assert_eq!((packed_shadow >> 16) as u8, got[0]);
            assert_eq!((packed_shadow >> 8) as u8, got[1]);
            assert_eq!(packed_shadow as u8, got[2]);
            assert_eq!(want, [got[0], got[1], got[2]]);
            assert_eq!(255, got[3]);
        }
    }
}
