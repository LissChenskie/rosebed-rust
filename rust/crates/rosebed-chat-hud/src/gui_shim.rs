// PORT-STUB: minimal local stand-in for `src/render/gui.zig`.
//
// Only what the three ported renderers reach is extracted: the `Ui` context,
// its `Scaled` resolution, the overlay begin/end, the rectangle and text mesh
// appends, the mesh draw calls, the pixel-UV helper and the stack-icon entry
// point. `MeshBuilder` is the real `rosebed-render-core` port and the GL entry
// points come from the real `rosebed-gl` crate. The `Ui` context itself,
// `Shader`, the texture handles and the draw-call plumbing stay local: the
// `rosebed-gui` port carries its own `PORT-STUB` shims and a different shape,
// and shader uniforms, GPU mesh upload and the 3D block icon still need the
// `world` block registry. The Zig allocator arguments are dropped (Rust owns
// its buffers).

use rosebed_gl::constants as gl;
use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::atlas_shim::Uv;
use crate::font_shim::{self, Font};
use crate::game_shim::Stack;

pub const GUI_TEXTURE_SIZE: f32 = 256.0;

/// `gui.opaque_texel`: a fully opaque texel used for solid-color quads.
pub const OPAQUE_TEXEL: Uv = Uv {
    u0: 201.5 / GUI_TEXTURE_SIZE,
    v0: 65.5 / GUI_TEXTURE_SIZE,
    u1: 201.5 / GUI_TEXTURE_SIZE,
    v1: 65.5 / GUI_TEXTURE_SIZE,
};

/// `gui.Scaled`: the GUI-space resolution after integer scaling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scaled {
    pub factor: f32,
    pub ortho_width: f32,
    pub ortho_height: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for Scaled {
    fn default() -> Self {
        Scaled {
            factor: 1.0,
            ortho_width: 0.0,
            ortho_height: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }
}

// PORT-STUB: opaque `Shader` handle. `Shader.zig` is ported in
// rosebed-render-gl, but that port keeps its own GL shim shape and this crate
// only needs an opaque handle to thread through the draw calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader;

/// Anything an atlas can bind as a texture source.
pub trait Bind {
    fn bind(&self, gl: &mut dyn Gl);
}

// PORT-STUB: texture handle standing in for `Atlas`'s GL texture; only the
// GL texture name is modelled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Texture(pub u32);

impl Bind for Texture {
    fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.0);
    }
}

impl Bind for Font {
    fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
    }
}

/// The texture atlases `Ui` carries; only the ones the ported files use.
#[derive(Clone, Copy, Debug, Default)]
pub struct Textures {
    pub terrain: Texture,
    pub gui: Texture,
    pub icons: Texture,
    pub items: Texture,
    pub achievement: Texture,
}

/// `gui.Ui`: everything a renderer needs from the frame, minus the allocator.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ui {
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

/// `gui.toNdc`: GUI-space pixels to normalized device coordinates.
pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

/// `gui.appendRectColor`: a solid-colored quad in GUI space.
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

/// `gui.appendRect`: a textured quad, opaque white.
pub fn append_rect(mesh: &mut MeshBuilder, x: f32, y: f32, w: f32, h: f32, uv: Uv, res: Scaled) {
    append_rect_color(mesh, x, y, w, h, uv, [255, 255, 255, 255], res);
}

/// `gui.beginOverlay`: disable depth testing and enable alpha blending.
pub fn begin_overlay(gl: &mut dyn Gl) {
    gl.disable(gl::DEPTH_TEST);
    gl.enable(gl::BLEND);
    gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

pub fn end_overlay(gl: &mut dyn Gl) {
    gl.disable(gl::BLEND);
    gl.enable(gl::DEPTH_TEST);
}

fn append_glyphs(
    mesh: &mut MeshBuilder,
    font: Font,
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
            font_shim::GLYPH_DRAW_SIZE,
            font_shim::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[c as usize]);
    }
}

/// `gui.appendTextColor`: the one-pixel offset shadow, then the text.
pub fn append_text_color(
    mesh: &mut MeshBuilder,
    font: Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), res);
    append_glyphs(mesh, font, text, x, y, color, res);
}

/// `gui.pixelUv`: a pixel rectangle in a texture as normalized UVs.
pub fn pixel_uv(x: f32, y: f32, w: f32, h: f32, tex_w: f32, tex_h: f32) -> Uv {
    Uv {
        u0: x / tex_w,
        v0: y / tex_h,
        u1: (x + w) / tex_w,
        v1: (y + h) / tex_h,
    }
}

/// `gui.shadowColor`: `renderString`'s `(rgb & 0xFCFCFC) >> 2`, alpha kept.
pub fn shadow_color(color: [u8; 4]) -> [u8; 4] {
    [
        (color[0] & 0xFC) >> 2,
        (color[1] & 0xFC) >> 2,
        (color[2] & 0xFC) >> 2,
        color[3],
    ]
}

/// `gui.drawTexturedMesh`: nothing to do for an empty mesh; otherwise bind the
/// texture and draw it.
pub fn draw_textured_mesh<M: Bind>(
    gl: &mut dyn Gl,
    mesh: &MeshBuilder,
    _shader: Shader,
    texture: M,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    texture.bind(gl);
    // PORT-STUB: shader uniform setup, GpuMesh upload and the draw call are
    // not ported yet.
}

/// `gui.drawColorMesh`: same, without a texture.
pub fn draw_color_mesh(_gl: &mut dyn Gl, mesh: &MeshBuilder, _shader: Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    // PORT-STUB: shader uniform setup, GpuMesh upload and the draw call are
    // not ported yet.
}

/// `gui.appendStackIcon`: PORT-STUB. The block/item icon, the stack count
/// label and the durability bar all need the not-yet-ported `world` block and
/// item registries, so nothing is appended here.
#[allow(clippy::too_many_arguments)]
pub fn append_stack_icon(
    _block_mesh: &mut MeshBuilder,
    _item_mesh: &mut MeshBuilder,
    _bar_mesh: &mut MeshBuilder,
    _text_mesh: &mut MeshBuilder,
    _font: Font,
    _stack: Stack,
    _x: f32,
    _y: f32,
    _res: Scaled,
) {
}
