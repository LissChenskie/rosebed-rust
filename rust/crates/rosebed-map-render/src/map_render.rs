//! Port of `src/render/map_render.zig`.
//!
//! Everything needed to draw a held map: the 128x128 face texture and the
//! white background around it, the marker quads, the name label, and the
//! swing/bob matrices that pose the board and the arm holding it.
//!
//! `gl`, `anaglyph`, `Font`, `MeshBuilder` and `world` are not ported yet, so
//! the smallest shims for exactly what this module uses live at the bottom of
//! the file, each marked `PORT-STUB:`.

use rosebed_core::math::{Mat4, util};

pub const FACE_SIZE: f32 = 128.0;
pub const BACKGROUND_MARGIN: f32 = 7.0;
pub const BOARD_SCALE: f32 = 0.015625;
pub const HELD_SCALE: f32 = 0.38;
pub const FACE_DEPTH: f32 = -0.01;
pub const MARKER_DEPTH: f32 = -0.02;
pub const LABEL_DEPTH: f32 = -0.04;

const ICON_COLUMNS: f32 = 4.0;
const MARKER_SCALE: [f32; 3] = [4.0, 4.0, 3.0];
const SHADE_FLAT: u32 = 220;
const SHADE_LIT: u32 = 255;
const SHADE_DARK: u32 = 180;
const BLANK_ALPHA_STEP: u8 = 8;
const BLANK_ALPHA_BASE: u8 = 16;

/// `@intFromFloat(face_size)`: the face is square, so one stride serves both
/// axes.
const FACE_STRIDE: usize = FACE_SIZE as usize;
/// One RGBA pixel per face texel.
pub const FACE_PIXELS: usize = FACE_STRIDE * FACE_STRIDE * 4;

/// `std.math.pi / 180.0` as f32: the multiplier used wherever a per-degree
/// angle meets a runtime f32.
const DEGREES: f32 = (std::f64::consts::PI / 180.0) as f32;

/// A constant angle in degrees, evaluated the way Zig evaluates the
/// comptime_float expression `amount * std.math.pi / 180.0`: at high precision,
/// rounded to f32 only where it is used.
const fn exact_degrees(amount: f64) -> f32 {
    (amount * std::f64::consts::PI / 180.0) as f32
}

const WHITE: [u8; 4] = [255, 255, 255, 255];

pub struct Surface {
    pub texture: gl::GlUint,
    pub pixels: [u8; FACE_PIXELS],
}

impl Default for Surface {
    fn default() -> Surface {
        Surface {
            texture: 0,
            pixels: [0; FACE_PIXELS],
        }
    }
}

impl Surface {
    pub fn init(gl: &mut dyn gl::Gl) -> Surface {
        let mut surface = Surface::default();
        gl.gen_textures(1, std::slice::from_mut(&mut surface.texture));
        gl.bind_texture(gl::TEXTURE_2D, surface.texture);
        gl.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST);
        gl.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST);
        gl.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE);
        gl.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE);
        gl.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::RGBA8,
            FACE_SIZE as gl::GlSizei,
            FACE_SIZE as gl::GlSizei,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            None,
        );
        surface
    }

    pub fn deinit(&self, gl: &mut dyn gl::Gl) {
        gl.delete_textures(1, &[self.texture]);
    }

    pub fn bind(&self, gl: &mut dyn gl::Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
    }

    pub fn upload(&mut self, gl: &mut dyn gl::Gl, colors: &[u8], desaturate: bool) {
        paint(&mut self.pixels, colors, desaturate);
        self.bind(gl);
        gl.pixel_storei(gl::UNPACK_ALIGNMENT, 1);
        gl.tex_sub_image_2d(
            gl::TEXTURE_2D,
            0,
            0,
            0,
            FACE_SIZE as gl::GlSizei,
            FACE_SIZE as gl::GlSizei,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            &self.pixels,
        );
    }
}

pub fn paint(pixels: &mut [u8], colors: &[u8], desaturate: bool) {
    let stride: usize = FACE_STRIDE;
    for (index, &shaded) in colors.iter().enumerate() {
        let tone = shaded / 4;
        let out = &mut pixels[index * 4..][0..4];
        if tone == 0 {
            let alpha =
                (((index + index / stride) & 1) as u8) * BLANK_ALPHA_STEP + BLANK_ALPHA_BASE;
            out.copy_from_slice(&[0, 0, 0, alpha]);
            continue;
        }

        let rgb = world::block::MapColor::from_backing_int(tone).rgb();
        let shade: u32 = match shaded & 3 {
            2 => SHADE_LIT,
            0 => SHADE_DARK,
            _ => SHADE_FLAT,
        };
        let shaded_rgb = anaglyph::tint(
            desaturate,
            [
                ((rgb >> 16 & 255) * shade / 255) as u8,
                ((rgb >> 8 & 255) * shade / 255) as u8,
                ((rgb & 255) * shade / 255) as u8,
            ],
        );
        out.copy_from_slice(&[shaded_rgb[0], shaded_rgb[1], shaded_rgb[2], 255]);
    }
}

pub const ARM_SIDES: [f32; 2] = [-1.0, 1.0];

pub fn base_matrix(swing: f32, equipped: f32, pitch: f32) -> Mat4 {
    let scale: f32 = 0.8;
    let bob = util::sin(swing.sqrt() * std::f32::consts::PI);
    let dip = util::sin(swing * std::f32::consts::PI);

    let mut transform = Mat4::translation(
        -bob * 0.4,
        util::sin(swing.sqrt() * std::f32::consts::PI * 2.0) * 0.2,
        -dip * 0.2,
    );

    let tilt =
        -util::cos((1.0 - pitch / 45.0 + 0.1).clamp(0.0, 1.0) * std::f32::consts::PI) * 0.5 + 0.5;
    transform = transform.mul(Mat4::translation(
        0.0,
        0.0 * scale - (1.0 - equipped) * 1.2 - tilt * 0.5 + 0.04,
        -0.9 * scale,
    ));
    transform = transform.mul(Mat4::rotation_y(exact_degrees(90.0)));
    transform.mul(Mat4::rotation_z(tilt * -85.0 * DEGREES))
}

pub fn arm_matrix(side: f32) -> Mat4 {
    let mut transform = Mat4::translation(-0.0, -0.6, 1.1 * side);
    transform = transform.mul(Mat4::rotation_x(-45.0 * side * DEGREES));
    transform = transform.mul(Mat4::rotation_z(exact_degrees(-90.0)));
    transform = transform.mul(Mat4::rotation_z(exact_degrees(59.0)));
    transform.mul(Mat4::rotation_y(-65.0 * side * DEGREES))
}

pub const BOARD_NORMAL: [f32; 3] = [0.0, 0.0, -1.0];

pub fn board_matrix(swing: f32) -> Mat4 {
    let bob = util::sin(swing.sqrt() * std::f32::consts::PI);
    let twist = util::sin(swing * swing * std::f32::consts::PI);

    let mut transform = Mat4::rotation_y(-twist * 20.0 * DEGREES);
    transform = transform.mul(Mat4::rotation_z(-bob * 20.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_x(-bob * 80.0 * DEGREES));

    transform = transform.mul(Mat4::scale(HELD_SCALE, HELD_SCALE, HELD_SCALE));
    transform = transform.mul(Mat4::rotation_y(exact_degrees(90.0)));
    transform = transform.mul(Mat4::rotation_z(exact_degrees(180.0)));
    transform = transform.mul(Mat4::translation(-1.0, -1.0, 0.0));
    transform.mul(Mat4::scale(BOARD_SCALE, BOARD_SCALE, BOARD_SCALE))
}

fn quad(
    mesh: &mut dyn MeshBuilder,
    corners: [[f32; 2]; 4],
    uvs: [[f32; 2]; 4],
    z: f32,
    color: [u8; 4],
) {
    let mut positions = [[0.0f32; 3]; 4];
    for (index, corner) in corners.iter().enumerate() {
        positions[index] = [corner[0], corner[1], z];
    }
    mesh.quad(positions, uvs, color);
}

pub fn append_background(mesh: &mut dyn MeshBuilder) {
    let low = 0.0 - BACKGROUND_MARGIN;
    let high = FACE_SIZE + BACKGROUND_MARGIN;
    quad(
        mesh,
        [[low, high], [high, high], [high, low], [low, low]],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        0.0,
        WHITE,
    );
}

pub fn append_face(mesh: &mut dyn MeshBuilder) {
    quad(
        mesh,
        [
            [0.0, FACE_SIZE],
            [FACE_SIZE, FACE_SIZE],
            [FACE_SIZE, 0.0],
            [0.0, 0.0],
        ],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        FACE_DEPTH,
        WHITE,
    );
}

pub fn append_markers(mesh: &mut dyn MeshBuilder, markers: &[world::map::Marker]) {
    for marker in markers {
        let centre_x = f32::from(marker.x) / 2.0 + FACE_SIZE / 2.0;
        let centre_y = f32::from(marker.z) / 2.0 + FACE_SIZE / 2.0;
        let spin = f32::from(marker.rotation) * 360.0 / 16.0 * DEGREES;
        let cos = spin.cos();
        let sin = spin.sin();

        let icon = f32::from(marker.icon);
        let column = icon % ICON_COLUMNS;
        let row = (icon / ICON_COLUMNS).floor();
        let left = column / ICON_COLUMNS;
        let top = row / ICON_COLUMNS;
        let right = (column + 1.0) / ICON_COLUMNS;
        let bottom = (row + 1.0) / ICON_COLUMNS;

        let local = [[-1.0f32, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
        let mut corners = [[0.0f32; 2]; 4];
        for (index, point) in local.iter().enumerate() {
            let sx = (point[0] - 2.0 / 16.0) * MARKER_SCALE[0];
            let sy = (point[1] + 2.0 / 16.0) * MARKER_SCALE[1];
            corners[index] = [
                centre_x + sx * cos - sy * sin,
                centre_y + sx * sin + sy * cos,
            ];
        }

        quad(
            mesh,
            corners,
            [[left, top], [right, top], [right, bottom], [left, bottom]],
            MARKER_DEPTH,
            WHITE,
        );
    }
}

pub fn append_label(mesh: &mut dyn MeshBuilder, font: &dyn font::Font, text: &[u8]) {
    let mut cursor: f32 = 0.0;
    for &c in text {
        let uv = font::glyph_uv(c);
        quad(
            mesh,
            [
                [cursor, 0.0],
                [cursor + font::GLYPH_DRAW_SIZE, 0.0],
                [cursor + font::GLYPH_DRAW_SIZE, font::GLYPH_DRAW_SIZE],
                [cursor, font::GLYPH_DRAW_SIZE],
            ],
            [
                [uv.u0, uv.v0],
                [uv.u1, uv.v0],
                [uv.u1, uv.v1],
                [uv.u0, uv.v1],
            ],
            LABEL_DEPTH,
            [0, 0, 0, 255],
        );
        cursor += f32::from(font.char_width(c));
    }
}

pub fn label_text(buffer: &mut [u8], id: i16) -> &[u8] {
    let text = format!("map_{id}");
    let bytes = text.as_bytes();
    if bytes.len() > buffer.len() {
        return &buffer[..0];
    }
    buffer[..bytes.len()].copy_from_slice(bytes);
    &buffer[..bytes.len()]
}

// ---------------------------------------------------------------------------
// PORT-STUB shims
//
// `gl`, `anaglyph`, `Font`, `MeshBuilder` and `world` are being ported in
// parallel elsewhere. Each stub below extracts only the surface `map_render.zig`
// touches, keeping the original behaviour so this module can later be pointed
// at the real types without changing the ported logic.
// ---------------------------------------------------------------------------

/// PORT-STUB: minimal `gl` shim. The OpenGL bindings are generated from the
/// GL headers and are not ported; this trait extracts exactly the entry points
/// `map_render.zig` calls, with the same names in snake_case. Constants are
/// typed by the argument they are passed as in the Zig calls.
pub mod gl {
    pub type GlUint = u32;
    pub type GlInt = i32;
    pub type GlEnum = u32;
    pub type GlSizei = i32;

    pub const TEXTURE_2D: GlEnum = 0x0DE1;
    pub const TEXTURE_MIN_FILTER: GlEnum = 0x2801;
    pub const TEXTURE_MAG_FILTER: GlEnum = 0x2800;
    pub const NEAREST: GlInt = 0x2600;
    pub const TEXTURE_WRAP_S: GlEnum = 0x2802;
    pub const TEXTURE_WRAP_T: GlEnum = 0x2803;
    pub const CLAMP_TO_EDGE: GlInt = 0x812F;
    pub const RGBA8: GlInt = 0x8058;
    pub const RGBA: GlEnum = 0x1908;
    pub const UNSIGNED_BYTE: GlEnum = 0x1401;
    pub const UNPACK_ALIGNMENT: GlEnum = 0x0CF5;

    pub trait Gl {
        fn gen_textures(&mut self, n: GlSizei, textures: &mut [GlUint]);
        fn bind_texture(&mut self, target: GlEnum, texture: GlUint);
        fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: GlInt);
        #[allow(clippy::too_many_arguments)]
        fn tex_image_2d(
            &mut self,
            target: GlEnum,
            level: GlInt,
            internalformat: GlInt,
            width: GlSizei,
            height: GlSizei,
            border: GlInt,
            format: GlEnum,
            ty: GlEnum,
            pixels: Option<&[u8]>,
        );
        fn delete_textures(&mut self, n: GlSizei, textures: &[GlUint]);
        fn pixel_storei(&mut self, pname: GlEnum, param: GlInt);
        #[allow(clippy::too_many_arguments)]
        fn tex_sub_image_2d(
            &mut self,
            target: GlEnum,
            level: GlInt,
            xoffset: GlInt,
            yoffset: GlInt,
            width: GlSizei,
            height: GlSizei,
            format: GlEnum,
            ty: GlEnum,
            pixels: &[u8],
        );
    }
}

/// PORT-STUB: minimal `world` shim, extracted from `src/world/root.zig`'s
/// re-exports of `block.zig` and `map.zig`. `MapColor` keeps the `enum(u4)`
/// backing values and the vanilla RGB palette; `Marker` keeps the four wire
/// fields.
pub mod world {
    pub mod block {
        #[repr(u8)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum MapColor {
            Air = 0,
            Grass = 1,
            Sand = 2,
            Cloth = 3,
            Tnt = 4,
            Ice = 5,
            Iron = 6,
            Foliage = 7,
            Snow = 8,
            Clay = 9,
            Dirt = 10,
            Stone = 11,
            Water = 12,
            Wood = 13,
        }

        impl MapColor {
            /// `@fromBackingInt(@intCast(tone))`: the cast to the `u4` backing
            /// type and the enum validity check both trap on bad values, which
            /// `panic!` mirrors.
            pub fn from_backing_int(value: u8) -> MapColor {
                match value {
                    0 => MapColor::Air,
                    1 => MapColor::Grass,
                    2 => MapColor::Sand,
                    3 => MapColor::Cloth,
                    4 => MapColor::Tnt,
                    5 => MapColor::Ice,
                    6 => MapColor::Iron,
                    7 => MapColor::Foliage,
                    8 => MapColor::Snow,
                    9 => MapColor::Clay,
                    10 => MapColor::Dirt,
                    11 => MapColor::Stone,
                    12 => MapColor::Water,
                    13 => MapColor::Wood,
                    _ => panic!("invalid enum value"),
                }
            }

            pub fn rgb(self) -> u32 {
                match self {
                    MapColor::Air => 0,
                    MapColor::Grass => 8368696,
                    MapColor::Sand => 16247203,
                    MapColor::Cloth => 10987431,
                    MapColor::Tnt => 16711680,
                    MapColor::Ice => 10526975,
                    MapColor::Iron => 10987431,
                    MapColor::Foliage => 31744,
                    MapColor::Snow => 16777215,
                    MapColor::Clay => 10791096,
                    MapColor::Dirt => 12020271,
                    MapColor::Stone => 7368816,
                    MapColor::Water => 4210943,
                    MapColor::Wood => 6837042,
                }
            }
        }
    }

    pub mod map {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Marker {
            pub icon: u8,
            pub x: i8,
            pub z: i8,
            pub rotation: u8,
        }
    }
}

/// PORT-STUB: minimal `anaglyph` shim, extracted from
/// `src/render/anaglyph.zig`. `map_render.zig` only calls `tint`; the pass and
/// GL masking helpers are not needed here.
pub mod anaglyph {
    pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
        if !enabled {
            return rgb;
        }
        let r = u32::from(rgb[0]);
        let g = u32::from(rgb[1]);
        let b = u32::from(rgb[2]);
        [
            ((r * 30 + g * 59 + b * 11) / 100) as u8,
            ((r * 30 + g * 70) / 100) as u8,
            ((r * 30 + b * 70) / 100) as u8,
        ]
    }
}

/// PORT-STUB: minimal `Font` shim, extracted from `src/render/Font.zig`.
/// `map_render.zig` reads the glyph atlas UVs, the glyph draw size and each
/// glyph's advance; the atlas texture and loading code are not needed.
pub mod font {
    pub const GLYPH_SIZE: f32 = 8.0;
    pub const GLYPH_DRAW_SIZE: f32 = 7.99;
    pub const TEXTURE_SIZE: f32 = 128.0;
    const COLS_PER_ROW: u8 = 16;

    /// `Atlas.Uv`.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Uv {
        pub u0: f32,
        pub v0: f32,
        pub u1: f32,
        pub v1: f32,
    }

    pub fn glyph_uv(c: u8) -> Uv {
        let col = f32::from(c % COLS_PER_ROW);
        let row = f32::from(c / COLS_PER_ROW);
        Uv {
            u0: col * GLYPH_SIZE / TEXTURE_SIZE,
            v0: row * GLYPH_SIZE / TEXTURE_SIZE,
            u1: (col * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
            v1: (row * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
        }
    }

    pub trait Font {
        fn char_width(&self, c: u8) -> u8;
    }
}

/// PORT-STUB: minimal `MeshBuilder` shim, extracted from
/// `src/render/MeshBuilder.zig`. `map_render.zig` only appends quads; the real
/// vertex/index port lives in `rosebed-render-core`, so this keeps the trait
/// surface and a recording implementation for tests.
pub mod mesh {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Quad {
        pub positions: [[f32; 3]; 4],
        pub uvs: [[f32; 2]; 4],
        pub color: [u8; 4],
    }

    pub trait MeshBuilder {
        fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]);
    }

    /// A `MeshBuilder` that just records the quads it is given.
    #[derive(Default)]
    pub struct QuadMesh {
        pub quads: Vec<Quad>,
    }

    impl MeshBuilder for QuadMesh {
        fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
            self.quads.push(Quad {
                positions,
                uvs,
                color,
            });
        }
    }
}

use mesh::MeshBuilder;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Call {
        GenTextures(i32),
        BindTexture(u32, u32),
        TexParameteri(u32, u32, i32),
        TexImage2D {
            target: u32,
            level: i32,
            internalformat: i32,
            width: i32,
            height: i32,
            border: i32,
            format: u32,
            ty: u32,
            pixels: Option<usize>,
        },
        DeleteTextures(Vec<u32>),
        PixelStorei(u32, i32),
        TexSubImage2D {
            target: u32,
            level: i32,
            xoffset: i32,
            yoffset: i32,
            width: i32,
            height: i32,
            format: u32,
            ty: u32,
            pixels: usize,
        },
    }

    #[derive(Default)]
    struct MockGl {
        calls: Vec<Call>,
        next_texture: gl::GlUint,
    }

    impl gl::Gl for MockGl {
        fn gen_textures(&mut self, n: gl::GlSizei, textures: &mut [gl::GlUint]) {
            self.calls.push(Call::GenTextures(n));
            for texture in textures {
                self.next_texture += 1;
                *texture = self.next_texture;
            }
        }

        fn bind_texture(&mut self, target: gl::GlEnum, texture: gl::GlUint) {
            self.calls.push(Call::BindTexture(target, texture));
        }

        fn tex_parameteri(&mut self, target: gl::GlEnum, pname: gl::GlEnum, param: gl::GlInt) {
            self.calls.push(Call::TexParameteri(target, pname, param));
        }

        fn tex_image_2d(
            &mut self,
            target: gl::GlEnum,
            level: gl::GlInt,
            internalformat: gl::GlInt,
            width: gl::GlSizei,
            height: gl::GlSizei,
            border: gl::GlInt,
            format: gl::GlEnum,
            ty: gl::GlEnum,
            pixels: Option<&[u8]>,
        ) {
            self.calls.push(Call::TexImage2D {
                target,
                level,
                internalformat,
                width,
                height,
                border,
                format,
                ty,
                pixels: pixels.map(<[u8]>::len),
            });
        }

        fn delete_textures(&mut self, n: gl::GlSizei, textures: &[gl::GlUint]) {
            assert_eq!(n as usize, textures.len());
            self.calls.push(Call::DeleteTextures(textures.to_vec()));
        }

        fn pixel_storei(&mut self, pname: gl::GlEnum, param: gl::GlInt) {
            self.calls.push(Call::PixelStorei(pname, param));
        }

        fn tex_sub_image_2d(
            &mut self,
            target: gl::GlEnum,
            level: gl::GlInt,
            xoffset: gl::GlInt,
            yoffset: gl::GlInt,
            width: gl::GlSizei,
            height: gl::GlSizei,
            format: gl::GlEnum,
            ty: gl::GlEnum,
            pixels: &[u8],
        ) {
            self.calls.push(Call::TexSubImage2D {
                target,
                level,
                xoffset,
                yoffset,
                width,
                height,
                format,
                ty,
                pixels: pixels.len(),
            });
        }
    }

    #[test]
    fn surface_init_binds_a_nearest_clamped_rgba8_texture() {
        let mut gl = MockGl::default();
        let surface = Surface::init(&mut gl);

        assert_eq!(surface.texture, 1);
        assert_eq!(surface.pixels, [0; FACE_PIXELS]);
        assert_eq!(
            gl.calls,
            vec![
                Call::GenTextures(1),
                Call::BindTexture(gl::TEXTURE_2D, 1),
                Call::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST),
                Call::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST),
                Call::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                Call::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
                Call::TexImage2D {
                    target: gl::TEXTURE_2D,
                    level: 0,
                    internalformat: gl::RGBA8,
                    width: 128,
                    height: 128,
                    border: 0,
                    format: gl::RGBA,
                    ty: gl::UNSIGNED_BYTE,
                    pixels: None,
                },
            ]
        );
    }

    #[test]
    fn surface_upload_paints_then_uploads_the_whole_face() {
        let mut gl = MockGl::default();
        let mut surface = Surface::init(&mut gl);
        gl.calls.clear();

        surface.upload(&mut gl, &[6, 0, 0, 0], false);

        // Tone 1 (grass) with the lit shade is the untouched palette colour.
        assert_eq!(&surface.pixels[..4], &[127, 178, 56, 255]);
        // Blank texels alternate their alpha with (index + index / stride) & 1.
        assert_eq!(&surface.pixels[4..8], &[0, 0, 0, 24]);
        assert_eq!(&surface.pixels[8..12], &[0, 0, 0, 16]);
        assert_eq!(
            gl.calls,
            vec![
                Call::BindTexture(gl::TEXTURE_2D, 1),
                Call::PixelStorei(gl::UNPACK_ALIGNMENT, 1),
                Call::TexSubImage2D {
                    target: gl::TEXTURE_2D,
                    level: 0,
                    xoffset: 0,
                    yoffset: 0,
                    width: 128,
                    height: 128,
                    format: gl::RGBA,
                    ty: gl::UNSIGNED_BYTE,
                    pixels: FACE_PIXELS,
                },
            ]
        );
    }

    #[test]
    fn surface_deinit_deletes_its_texture() {
        let mut gl = MockGl::default();
        let surface = Surface::init(&mut gl);
        gl.calls.clear();

        surface.deinit(&mut gl);
        assert_eq!(gl.calls, vec![Call::DeleteTextures(vec![1])]);
    }

    #[test]
    fn paint_shades_each_tone_by_the_low_two_bits() {
        let mut pixels = [0u8; 4 * 3];
        // Tone 1 (grass) at each shade: 0 = dark, 1 = flat, 2 = lit.
        paint(&mut pixels, &[4, 5, 6], false);

        assert_eq!(&pixels[0..4], &[89, 125, 39, 255]);
        assert_eq!(&pixels[4..8], &[109, 153, 48, 255]);
        assert_eq!(&pixels[8..12], &[127, 178, 56, 255]);
    }

    #[test]
    fn paint_desaturates_through_the_anaglyph_tint() {
        let mut pixels = [0u8; 4];
        paint(&mut pixels, &[6], true);
        assert_eq!(&pixels, &[149, 162, 77, 255]);
    }

    #[test]
    fn paint_leaves_blank_texels_black_with_a_checker_alpha() {
        let mut pixels = [0u8; 4 * 4];
        paint(&mut pixels, &[0, 0, 0, 0], false);
        assert_eq!(
            &pixels,
            &[0, 0, 0, 16, 0, 0, 0, 24, 0, 0, 0, 16, 0, 0, 0, 24]
        );
    }

    #[test]
    fn append_background_quads_the_margin_around_the_face() {
        let mut mesh = mesh::QuadMesh::default();
        append_background(&mut mesh);

        assert_eq!(
            mesh.quads,
            vec![mesh::Quad {
                positions: [
                    [-7.0, 135.0, 0.0],
                    [135.0, 135.0, 0.0],
                    [135.0, -7.0, 0.0],
                    [-7.0, -7.0, 0.0],
                ],
                uvs: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                color: WHITE,
            }]
        );
    }

    #[test]
    fn append_face_quads_the_face_at_the_face_depth() {
        let mut mesh = mesh::QuadMesh::default();
        append_face(&mut mesh);

        assert_eq!(
            mesh.quads,
            vec![mesh::Quad {
                positions: [
                    [0.0, 128.0, FACE_DEPTH],
                    [128.0, 128.0, FACE_DEPTH],
                    [128.0, 0.0, FACE_DEPTH],
                    [0.0, 0.0, FACE_DEPTH],
                ],
                uvs: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                color: WHITE,
            }]
        );
    }

    #[test]
    fn append_markers_centres_rotates_and_atlases_each_icon() {
        let mut mesh = mesh::QuadMesh::default();
        append_markers(
            &mut mesh,
            &[world::map::Marker {
                icon: 5,
                x: 2,
                z: -4,
                rotation: 4,
            }],
        );

        assert_eq!(mesh.quads.len(), 1);
        let quad = mesh.quads[0];
        // Centre (65, 62) and a quarter turn: each local point (px, py) with
        // scaled offset (sx, sy) lands at (65 - sy, 62 + sx).
        let expected = [
            [65.0 - 4.5, 62.0 - 4.5],
            [65.0 - 4.5, 62.0 + 3.5],
            [65.0 + 3.5, 62.0 + 3.5],
            [65.0 + 3.5, 62.0 - 4.5],
        ];
        for (corner, expected) in quad.positions.iter().zip(expected) {
            assert!((corner[0] - expected[0]).abs() < 1.0e-4);
            assert!((corner[1] - expected[1]).abs() < 1.0e-4);
            assert_eq!(corner[2], MARKER_DEPTH);
        }
        // Icon 5 is the second cell of the second row of a 4x4 atlas.
        assert_eq!(
            quad.uvs,
            [[0.25, 0.25], [0.5, 0.25], [0.5, 0.5], [0.25, 0.5]]
        );
        assert_eq!(quad.color, WHITE);
    }

    struct FixedFont;

    impl font::Font for FixedFont {
        fn char_width(&self, c: u8) -> u8 {
            if c == b' ' { 3 } else { 5 }
        }
    }

    #[test]
    fn append_label_advances_by_each_glyphs_width() {
        let mut mesh = mesh::QuadMesh::default();
        append_label(&mut mesh, &FixedFont, b"a b");

        assert_eq!(mesh.quads.len(), 3);
        let first = font::glyph_uv(b'a');
        assert_eq!(
            mesh.quads[0].uvs,
            [
                [first.u0, first.v0],
                [first.u1, first.v0],
                [first.u1, first.v1],
                [first.u0, first.v1]
            ]
        );
        assert_eq!(mesh.quads[0].positions[0], [0.0, 0.0, LABEL_DEPTH]);
        assert_eq!(mesh.quads[1].positions[0], [5.0, 0.0, LABEL_DEPTH]);
        assert_eq!(mesh.quads[2].positions[0], [8.0, 0.0, LABEL_DEPTH]);
        assert_eq!(mesh.quads[0].color, [0, 0, 0, 255]);
    }

    #[test]
    fn label_text_formats_the_map_id_or_gives_up_on_a_short_buffer() {
        let mut buffer = [0u8; 16];
        assert_eq!(label_text(&mut buffer, 42), b"map_42");
        assert_eq!(label_text(&mut buffer, -3), b"map_-3");

        let mut tiny = [0u8; 3];
        assert_eq!(label_text(&mut tiny, 42), b"");
    }

    #[test]
    fn board_matrix_at_rest_positions_the_board() {
        let m = board_matrix(0.0);
        assert!((m.m[12] - 0.0).abs() < 1.0e-6);
        assert!((m.m[13] - 0.38).abs() < 1.0e-6);
        assert!((m.m[14] + 0.38).abs() < 1.0e-6);
    }

    #[test]
    fn arm_matrix_offsets_the_arm_sideways() {
        let m = arm_matrix(1.0);
        assert!((m.m[12] - 0.0).abs() < 1.0e-6);
        assert!((m.m[13] + 0.6).abs() < 1.0e-6);
        assert!((m.m[14] - 1.1).abs() < 1.0e-6);

        let other = arm_matrix(-1.0);
        assert!((other.m[14] + 1.1).abs() < 1.0e-6);
    }

    #[test]
    fn base_matrix_at_full_pitch_sits_at_the_equipped_offset() {
        let m = base_matrix(0.0, 1.0, 45.0);
        let tilt = -util::cos((0.1f32 * std::f32::consts::PI).clamp(0.0, 1.0)) * 0.5 + 0.5;
        assert!((m.m[12] - 0.0).abs() < 1.0e-6);
        assert!((m.m[13] - (-tilt * 0.5 + 0.04)).abs() < 1.0e-6);
        assert!((m.m[14] + 0.72).abs() < 1.0e-6);
    }
}
