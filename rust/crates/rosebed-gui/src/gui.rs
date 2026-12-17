//! Port of `src/render/gui.zig`.
//!
//! Port conventions shared with the rest of `rust/`:
//! - `gpa: std.mem.Allocator` parameters are not carried over; Rust mesh
//!   memory is a `Vec` and `deinit` is `Drop`.
//! - The generated `gl` OpenGL bindings are replaced by the workspace
//!   [`rosebed_gl::Gl`] trait.
//! - Fonts are passed by reference (`&Font`) because the original struct is a
//!   256-byte table copied by value in Zig.

use std::f32::consts::PI;

use rosebed_atlas::atlas::{tile_uv, Atlas, Uv};
use rosebed_block::block::{self, Block, Bounds, FaceTextures, Side};
use rosebed_chunk_renderer::gpu_mesh::GpuMesh;
use rosebed_font::font::Font;
use rosebed_gl::constants::{BLEND, DEPTH_TEST, ONE_MINUS_SRC_ALPHA, SRC_ALPHA, TEXTURE0};
use rosebed_gl::Gl;
use rosebed_inventory::inventory::{self, ItemStack};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::colorizer;
use rosebed_render_gl::shader::{Shader, Uniform};
use rosebed_textures::textures::Textures;

pub use rosebed_render_core::mesh_builder::Vertex;

// ---------------------------------------------------------------------------
// Bridges to the GL traits the ported render crates still expose.
// ---------------------------------------------------------------------------

/// Anything `draw_textured_mesh` can bind: an atlas or the font.
pub trait Texture {
    fn bind(&self, gl: &mut dyn Gl);

    /// The underlying GL texture name, for instrumentation and tests.
    fn debug_id(&self) -> u32 {
        0
    }
}

impl Texture for Atlas {
    fn bind(&self, gl: &mut dyn Gl) {
        Atlas::bind(self, gl);
    }

    fn debug_id(&self) -> u32 {
        self.texture
    }
}

impl Texture for Font {
    fn bind(&self, gl: &mut dyn Gl) {
        Font::bind(self, gl);
    }

    fn debug_id(&self) -> u32 {
        self.texture
    }
}

/// `Font.glyphUv` returns the font crate's own `Uv`; convert it to the atlas
/// `Uv` the mesh helpers take.
fn glyph_uv(c: u8) -> Uv {
    let uv = Font::glyph_uv(c);
    Uv {
        u0: uv.u0,
        v0: uv.v0,
        u1: uv.u1,
        v1: uv.v1,
    }
}

/// `chunk_mesher.renderColor`, rebuilt on the real block registry and
/// colorizer.
fn render_color(id: Block, metadata: u8) -> [u8; 3] {
    if id != Block::leaves {
        return colorizer::WHITE;
    }
    if metadata & 1 == 1 {
        colorizer::PINE
    } else if metadata & 2 == 2 {
        colorizer::BIRCH
    } else {
        colorizer::FOLIAGE_DEFAULT
    }
}

fn cropped_uv(edge: f32, opposite: f32, bounds: Bounds, axis: usize, corner: f32) -> f32 {
    rosebed_chunk_mesher::chunk_mesher::cropped_uv(edge, opposite, bounds, axis, corner)
}

/// `Stack.blockMeta`: the low nibble of the damage field.
fn block_meta(stack: ItemStack) -> u8 {
    (stack.meta & 0xF) as u8
}

/// `Stack.isDamaged`.
fn is_damaged(stack: ItemStack) -> bool {
    stack.max_damage() > 0 && stack.meta > 0
}

// ---------------------------------------------------------------------------
// The port proper.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Ui {
    // `gpa: std.mem.Allocator` is not carried over.
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

pub const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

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

pub fn begin_overlay(gl: &mut dyn Gl) {
    gl.disable(DEPTH_TEST);
    gl.enable(BLEND);
    gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
}

pub fn end_overlay(gl: &mut dyn Gl) {
    gl.disable(BLEND);
    gl.enable(DEPTH_TEST);
}

pub fn append_centered_text(
    mesh: &mut MeshBuilder,
    font: &Font,
    line: &[u8],
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let width: f32 = font.string_width(line) as f32;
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

pub fn draw_dirt_background(gl: &mut dyn Gl, ui: Ui) {
    let mut mesh = MeshBuilder::default();
    append_dirt(&mut mesh, ui.res);
    draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.dirt);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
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

#[test]
fn shadow_color_matches_render_strings_rgb_and_0xfcfcfc_shifted_by_2() {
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
            glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[c as usize]);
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

pub fn append_text(mesh: &mut MeshBuilder, font: &Font, text: &[u8], x: f32, y: f32, res: Scaled) {
    append_text_color(mesh, font, text, x, y, [255, 255, 255, 255], res);
}

#[derive(Clone, Copy, Debug, PartialEq)]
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
        [self.x + sx * cos - sy * sin, self.y + sx * sin + sy * cos]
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
        let uv = glyph_uv(c);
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
        cursor += f32::from(font.char_width[c as usize]);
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
    append_glyphs_transformed(
        mesh,
        font,
        text,
        x + 1.0,
        y + 1.0,
        shadow_color(color),
        transform,
        res,
    );
    append_glyphs_transformed(mesh, font, text, x, y, color, transform, res);
}

pub fn draw_textured_mesh(
    gl: &mut dyn Gl,
    mesh: &MeshBuilder,
    shader: &Shader,
    texture: &dyn Texture,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    log_draw(mesh, texture);
    let gpu = GpuMesh::upload(gl, mesh);
    shader.use_program(gl);
    gl.active_texture(TEXTURE0);
    texture.bind(gl);
    shader.set_int(gl, Uniform::UAtlas, 0);
    shader.set_int(gl, Uniform::UFogEnabled, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 1);
    shader.set_int(gl, Uniform::UTextured, 1);
    shader.set_vec4(gl, Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(gl, Uniform::UViewProj, IDENTITY);
    gpu.draw(gl);
    gpu.deinit(gl);
}

/// Temporary instrumentation: logs the first draws of a process with their
/// mesh size, texture name and NDC bounds.
fn log_draw(mesh: &MeshBuilder, texture: &dyn Texture) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static DRAWS: AtomicU32 = AtomicU32::new(0);
    let call = DRAWS.fetch_add(1, Ordering::Relaxed);
    if call >= 120 {
        return;
    }
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for vertex in &mesh.vertices {
        min[0] = min[0].min(vertex.x);
        min[1] = min[1].min(vertex.y);
        max[0] = max[0].max(vertex.x);
        max[1] = max[1].max(vertex.y);
    }
    log_line(&format!(
        "rosebed: draw#{call} tex={} verts={} idx={} ndc=({:.2},{:.2})-({:.2},{:.2})",
        texture.debug_id(),
        mesh.vertices.len(),
        mesh.indices.len(),
        min[0],
        min[1],
        max[0],
        max[1],
    ));
}

fn log_line(message: &str) {
    #[cfg(target_os = "android")]
    {
        use std::ffi::{CString, c_char, c_int};
        unsafe extern "C" {
            fn __android_log_print(
                prio: c_int,
                tag: *const c_char,
                fmt: *const c_char,
                ...
            ) -> c_int;
        }
        const ANDROID_LOG_INFO: c_int = 4;
        let tag = c"rosebed";
        let fmt = c"%s";
        let msg = CString::new(message).unwrap_or_default();
        unsafe {
            __android_log_print(ANDROID_LOG_INFO, tag.as_ptr(), fmt.as_ptr(), msg.as_ptr());
        }
    }
    #[cfg(not(target_os = "android"))]
    eprintln!("{message}");
}

pub fn draw_color_mesh(gl: &mut dyn Gl, mesh: &MeshBuilder, shader: &Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    let gpu = GpuMesh::upload(gl, mesh);
    shader.use_program(gl);
    shader.set_int(gl, Uniform::UFogEnabled, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 0);
    shader.set_int(gl, Uniform::UTextured, 0);
    shader.set_vec4(gl, Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(gl, Uniform::UViewProj, IDENTITY);
    gpu.draw(gl);
    gpu.deinit(gl);
}

const ISO_LIGHT_AMBIENT: f32 = 0.4;
const ISO_LIGHT_DIFFUSE: f32 = 0.6;

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

const LIGHT_SETUP_PITCH: f32 = 120.0;
const ICON_PITCH: f32 = 210.0;
const ICON_YAW: f32 = -45.0;

fn rotate_x(v: [f32; 3], degrees: f32) -> [f32; 3] {
    let a = degrees * PI / 180.0;
    let c = a.cos();
    let s = a.sin();
    [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
}

fn rotate_y(v: [f32; 3], degrees: f32) -> [f32; 3] {
    let a = degrees * PI / 180.0;
    let c = a.cos();
    let s = a.sin();
    [c * v[0] + s * v[2], v[1], c * v[2] - s * v[0]]
}

fn eye_normal(normal: [f32; 3]) -> [f32; 3] {
    let turned = rotate_x(rotate_y(normal, ICON_YAW), ICON_PITCH);
    normalize3([turned[0], turned[1], -turned[2]])
}

fn eye_light(direction: [f32; 3]) -> [f32; 3] {
    rotate_x(normalize3(direction), LIGHT_SETUP_PITCH)
}

fn iso_face_brightness(normal: [f32; 3]) -> f32 {
    let n = eye_normal(normal);
    let light0 = eye_light([0.2, 1.0, -0.7]);
    let light1 = eye_light([-0.2, 1.0, 0.7]);
    let d0 = (n[0] * light0[0] + n[1] * light0[1] + n[2] * light0[2]).max(0.0);
    let d1 = (n[0] * light1[0] + n[1] * light1[1] + n[2] * light1[2]).max(0.0);
    (ISO_LIGHT_AMBIENT + ISO_LIGHT_DIFFUSE * d0 + ISO_LIGHT_DIFFUSE * d1).min(1.0)
}

fn iso_brightness_up() -> f32 {
    iso_face_brightness([0.0, 1.0, 0.0])
}

fn iso_brightness_south() -> f32 {
    iso_face_brightness([0.0, 0.0, 1.0])
}

fn iso_brightness_east() -> f32 {
    iso_face_brightness([1.0, 0.0, 0.0])
}

const ISO_S2: f32 = std::f32::consts::FRAC_1_SQRT_2;
// sqrt(3)/2, spelled out: `f32::sqrt` is not const.
const ISO_S3: f32 = 0.866_025_4;
const ISO_SCALE: f32 = 10.0;

fn iso_offset(vx: f32, vy: f32, vz: f32) -> [f32; 2] {
    [
        ISO_SCALE * ISO_S2 * (vx - vz),
        ISO_SCALE * (0.5 * ISO_S2 * (vx + vz) - ISO_S3 * vy),
    ]
}

const ISO_UP_CORNERS: [[f32; 3]; 4] = [
    [0.0, 1.0, 1.0],
    [0.0, 1.0, 0.0],
    [1.0, 1.0, 0.0],
    [1.0, 1.0, 1.0],
];
const ISO_SOUTH_CORNERS: [[f32; 3]; 4] = [
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 0.0, 1.0],
];
const ISO_EAST_CORNERS: [[f32; 3]; 4] = [
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 1.0, 0.0],
    [1.0, 0.0, 0.0],
];

fn shade_channel(channel: u8, brightness: f32) -> u8 {
    (f32::from(channel) * brightness).round() as u8
}

#[allow(clippy::too_many_arguments)]
fn append_iso_face(
    mesh: &mut MeshBuilder,
    corners: [[f32; 3]; 4],
    axis: usize,
    axis_u: usize,
    axis_v: usize,
    bounds: block::Bounds,
    inset: f32,
    tile: u8,
    brightness: f32,
    tint: [u8; 3],
    x: f32,
    y: f32,
    res: Scaled,
) {
    let uv = tile_uv(tile);
    let mut uvs = [[0.0f32; 2]; 4];
    let mut positions = [[0.0f32; 3]; 4];
    for (i, corner) in corners.iter().enumerate() {
        let mut c = *corner;
        for a in 0..3 {
            c[a] = if corner[a] == 0.0 {
                bounds.min[a]
            } else {
                bounds.max[a]
            };
        }
        c[axis] -= inset;
        let offset = iso_offset(c[0] - 0.5, c[1] - 0.5, c[2] - 0.5);
        let ndc = to_ndc(x + 8.0 + offset[0], y + 8.0 + offset[1], res);
        positions[i] = [ndc[0], ndc[1], 0.0];

        let u_edge = if i < 2 { uv.u0 } else { uv.u1 };
        let v_edge = if i == 0 || i == 3 { uv.v1 } else { uv.v0 };
        uvs[i] = [
            cropped_uv(
                u_edge,
                if i < 2 { uv.u1 } else { uv.u0 },
                bounds,
                axis_u,
                corner[axis_u],
            ),
            cropped_uv(
                v_edge,
                if i == 0 || i == 3 { uv.v0 } else { uv.v1 },
                bounds,
                axis_v,
                corner[axis_v],
            ),
        ];
    }
    mesh.quad(
        positions,
        uvs,
        [
            shade_channel(tint[0], brightness),
            shade_channel(tint[1], brightness),
            shade_channel(tint[2], brightness),
            255,
        ],
    );
}

pub fn append_block_icon_3d(
    mesh: &mut MeshBuilder,
    id: Block,
    meta: u8,
    x: f32,
    y: f32,
    res: Scaled,
) {
    let mut textures = id.face_textures();
    if id == Block::log {
        let side_tile = block::log_side_tile(meta);
        textures.set(Side::South, side_tile);
        textures.set(Side::East, side_tile);
    } else if id == Block::wool {
        textures = FaceTextures::init_fill(block::wool_tile(meta));
    } else if id == Block::slab || id == Block::slab_double {
        textures = block::slab_textures(meta);
    }
    let inset = id.side_inset();
    let tint = render_color(id, meta);
    for bounds in id.item_render_boxes() {
        append_iso_face(
            mesh,
            ISO_UP_CORNERS,
            1,
            0,
            2,
            *bounds,
            0.0,
            textures.get(Side::Up),
            iso_brightness_up(),
            tint,
            x,
            y,
            res,
        );
        append_iso_face(
            mesh,
            ISO_SOUTH_CORNERS,
            2,
            0,
            1,
            *bounds,
            inset,
            textures.get(Side::South),
            iso_brightness_south(),
            tint,
            x,
            y,
            res,
        );
        append_iso_face(
            mesh,
            ISO_EAST_CORNERS,
            0,
            2,
            1,
            *bounds,
            inset,
            textures.get(Side::East),
            iso_brightness_east(),
            tint,
            x,
            y,
            res,
        );
    }
}

fn append_durability_bar(
    mesh: &mut MeshBuilder,
    stack: ItemStack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    let wear = f32::from(stack.meta) / f32::from(stack.max_damage());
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

#[allow(clippy::too_many_arguments)]
pub fn append_stack_icon(
    block_mesh: &mut MeshBuilder,
    item_mesh: &mut MeshBuilder,
    bar_mesh: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: &Font,
    stack: ItemStack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    match stack.id {
        inventory::Id::Block(id) => {
            if let Some(tile) = id.flat_item_tile(block_meta(stack)) {
                append_rect(
                    block_mesh,
                    x,
                    y,
                    ICON_SIZE,
                    ICON_SIZE,
                    tile_uv(tile),
                    res,
                );
            } else {
                append_block_icon_3d(block_mesh, id, block_meta(stack), x, y, res);
            }
        }
        inventory::Id::Item(id) => {
            if let Some(tile) = id.icon_tile(stack.meta) {
                append_rect(
                    item_mesh,
                    x,
                    y,
                    ICON_SIZE,
                    ICON_SIZE,
                    tile_uv(tile),
                    res,
                );
            }
        }
    }

    if stack.count > 1 {
        let label = stack.count.to_string();
        let label_width: f32 = font.string_width(label.as_bytes()) as f32;
        append_text(
            text_mesh,
            font,
            label.as_bytes(),
            x + 17.0 - label_width,
            y + 9.0,
            res,
        );
    }

    if is_damaged(stack) {
        append_durability_bar(bar_mesh, stack, x, y, res);
    }
}

#[test]
fn an_icon_face_carries_the_blocks_render_color_not_bare_white() {
    let res = scaled_resolution(854.0, 480.0, 2.0);

    let mut stone = MeshBuilder::default();
    append_block_icon_3d(&mut stone, Block::stone, 0, 0.0, 0.0, res);
    assert_eq!([255, 255, 255, 255], stone.vertices[0].color);
    assert_eq!([189, 189, 189, 255], stone.vertices[4].color);
    assert_eq!([216, 216, 216, 255], stone.vertices[8].color);

    let mut oak = MeshBuilder::default();
    append_block_icon_3d(&mut oak, Block::leaves, 0, 0.0, 0.0, res);
    assert_eq!([72, 181, 24, 255], oak.vertices[0].color);

    let mut pine = MeshBuilder::default();
    append_block_icon_3d(&mut pine, Block::leaves, 1, 0.0, 0.0, res);
    assert_eq!([97, 153, 97, 255], pine.vertices[0].color);

    let mut birch = MeshBuilder::default();
    append_block_icon_3d(&mut birch, Block::leaves, 2, 0.0, 0.0, res);
    assert_eq!([128, 167, 85, 255], birch.vertices[0].color);
}

#[test]
fn the_icon_cube_projects_to_the_hexagon_render_block_on_inventory_draws() {
    let top = iso_offset(-0.5, 0.5, -0.5);
    let upper_right = iso_offset(0.5, 0.5, -0.5);
    let bottom = iso_offset(0.5, -0.5, 0.5);

    assert!((top[0] - 0.0).abs() < 1.0e-4);
    assert!((top[1] - -7.8657).abs() < 1.0e-3);
    assert!((upper_right[0] - 7.0711).abs() < 1.0e-3);
    assert!((upper_right[1] - -4.3301).abs() < 1.0e-3);
    assert!((bottom[1] - 7.8657).abs() < 1.0e-3);
}

#[test]
fn the_trapdoors_inventory_icon_is_a_plate_not_a_cube() {
    let res = scaled_resolution(640.0, 480.0, 1.0);

    let mut stone = MeshBuilder::default();
    append_block_icon_3d(&mut stone, Block::stone, 0, 0.0, 0.0, res);

    let mut trapdoor = MeshBuilder::default();
    append_block_icon_3d(&mut trapdoor, Block::trapdoor, 0, 0.0, 0.0, res);

    assert_eq!(stone.vertices.len(), trapdoor.vertices.len());
    assert!(icon_height(&trapdoor) < icon_height(&stone));
    assert!((icon_width(&stone) - icon_width(&trapdoor)).abs() < 1.0e-6);
}

#[allow(dead_code)] // only the icon tests measure meshes
fn icon_height(mesh: &MeshBuilder) -> f32 {
    let mut lowest: f32 = f32::MAX;
    let mut highest: f32 = -f32::MAX;
    for vertex in &mesh.vertices {
        lowest = lowest.min(vertex.y);
        highest = highest.max(vertex.y);
    }
    highest - lowest
}

#[allow(dead_code)] // only the icon tests measure meshes
fn icon_width(mesh: &MeshBuilder) -> f32 {
    let mut lowest: f32 = f32::MAX;
    let mut highest: f32 = -f32::MAX;
    for vertex in &mesh.vertices {
        lowest = lowest.min(vertex.x);
        highest = highest.max(vertex.x);
    }
    highest - lowest
}