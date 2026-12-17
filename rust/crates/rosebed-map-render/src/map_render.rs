//! Port of `src/render/map_render.zig`.
//!
//! Everything needed to draw a held map: the 128x128 face texture and the
//! white background around it, the marker quads, the name label, and the
//! swing/bob matrices that pose the board and the arm holding it.
//!
//! The ported dependencies are the real workspace crates: `rosebed-gl` for
//! the GL entry points, `rosebed-block` for the map palette, `rosebed-map`
//! for markers, `rosebed-weather-render` for the anaglyph tint, `rosebed-font`
//! for glyph metrics, and `rosebed-render-core` for the mesh builder.

use rosebed_block::block::MapColor;
use rosebed_core::math::{Mat4, util};
use rosebed_font::font::Font;
use rosebed_gl::constants as gl;
use rosebed_gl::{GLint, GLsizei, GLuint, Gl};
use rosebed_map::map::Marker;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_weather_render::anaglyph;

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
    pub texture: GLuint,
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
    pub fn init(gl: &mut dyn Gl) -> Surface {
        let mut surface = Surface::default();
        gl.gen_textures(std::slice::from_mut(&mut surface.texture));
        gl.bind_texture(gl::TEXTURE_2D, surface.texture);
        gl.tex_parameter_i(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as GLint);
        gl.tex_parameter_i(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as GLint);
        gl.tex_parameter_i(
            gl::TEXTURE_2D,
            gl::TEXTURE_WRAP_S,
            gl::CLAMP_TO_EDGE as GLint,
        );
        gl.tex_parameter_i(
            gl::TEXTURE_2D,
            gl::TEXTURE_WRAP_T,
            gl::CLAMP_TO_EDGE as GLint,
        );
        gl.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::RGBA8 as GLint,
            FACE_SIZE as GLsizei,
            FACE_SIZE as GLsizei,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            None,
        );
        surface
    }

    pub fn deinit(&self, gl: &mut dyn Gl) {
        gl.delete_textures(&[self.texture]);
    }

    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
    }

    pub fn upload(&mut self, gl: &mut dyn Gl, colors: &[u8], desaturate: bool) {
        paint(&mut self.pixels, colors, desaturate);
        self.bind(gl);
        gl.pixel_store_i(gl::UNPACK_ALIGNMENT, 1);
        gl.tex_sub_image_2d(
            gl::TEXTURE_2D,
            0,
            0,
            0,
            FACE_SIZE as GLsizei,
            FACE_SIZE as GLsizei,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            &self.pixels,
        );
    }
}

/// `@fromBackingInt(@intCast(tone))` for `world.block.MapColor`.
///
/// `rosebed-block`'s `MapColor` is a plain enum with no integer conversion,
/// so the 14 palette tones are matched explicitly. The Zig cast to the `u4`
/// backing type traps on any value outside the enum, which the catch-all
/// `panic!` mirrors.
fn map_color_from_tone(tone: u8) -> MapColor {
    match tone {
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

        let rgb = map_color_from_tone(tone).rgb();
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
    mesh: &mut MeshBuilder,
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

pub fn append_background(mesh: &mut MeshBuilder) {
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

pub fn append_face(mesh: &mut MeshBuilder) {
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

pub fn append_markers(mesh: &mut MeshBuilder, markers: &[Marker]) {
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

pub fn append_label(mesh: &mut MeshBuilder, font: &Font, text: &[u8]) {
    let mut cursor: f32 = 0.0;
    for &c in text {
        let uv = Font::glyph_uv(c);
        quad(
            mesh,
            [
                [cursor, 0.0],
                [cursor + Font::GLYPH_DRAW_SIZE, 0.0],
                [cursor + Font::GLYPH_DRAW_SIZE, Font::GLYPH_DRAW_SIZE],
                [cursor, Font::GLYPH_DRAW_SIZE],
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
        cursor += f32::from(font.char_width[usize::from(c)]);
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

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gl::{GLbitfield, GLboolean, GLenum, GLfloat, NullGl};

    /// The quad shape the ported append helpers produce, rebuilt from the
    /// [`MeshBuilder`]'s vertices so the original assertions still read the
    /// same fields.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Quad {
        positions: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        color: [u8; 4],
    }

    struct Recorded {
        quads: Vec<Quad>,
    }

    /// Every append helper emits whole 4-vertex quads, so chunking the vertex
    /// list recovers them.
    fn recorded(mesh: &MeshBuilder) -> Recorded {
        Recorded {
            quads: mesh
                .vertices
                .chunks_exact(4)
                .map(|vertices| Quad {
                    positions: std::array::from_fn(|index| {
                        let vertex = vertices[index];
                        [vertex.x, vertex.y, vertex.z]
                    }),
                    uvs: std::array::from_fn(|index| {
                        let vertex = vertices[index];
                        [vertex.u, vertex.v]
                    }),
                    color: vertices[0].color,
                })
                .collect(),
        }
    }

    #[derive(Debug, PartialEq)]
    enum Call {
        GenTextures(GLsizei),
        BindTexture(GLenum, GLuint),
        TexParameteri(GLenum, GLenum, GLenum),
        TexImage2D {
            target: GLenum,
            level: GLint,
            internalformat: GLenum,
            width: GLsizei,
            height: GLsizei,
            border: GLint,
            format: GLenum,
            ty: GLenum,
            pixels: Option<usize>,
        },
        DeleteTextures(Vec<GLuint>),
        PixelStorei(GLenum, GLint),
        TexSubImage2D {
            target: GLenum,
            level: GLint,
            xoffset: GLint,
            yoffset: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            ty: GLenum,
            pixels: usize,
        },
    }

    /// Records the GL calls the map renderer makes and delegates everything
    /// else to [`NullGl`].
    #[derive(Default)]
    struct MockGl {
        null: NullGl,
        calls: Vec<Call>,
        next_texture: GLuint,
    }

    impl Gl for MockGl {
        fn gen_textures(&mut self, textures: &mut [GLuint]) {
            self.calls
                .push(Call::GenTextures(textures.len() as GLsizei));
            for texture in textures {
                self.next_texture += 1;
                *texture = self.next_texture;
            }
        }

        fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
            self.calls.push(Call::BindTexture(target, texture));
        }

        fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
            self.calls
                .push(Call::TexParameteri(target, pname, param as GLenum));
        }

        fn tex_image_2d(
            &mut self,
            target: GLenum,
            level: GLint,
            internal_format: GLint,
            width: GLsizei,
            height: GLsizei,
            border: GLint,
            format: GLenum,
            ty: GLenum,
            pixels: Option<&[u8]>,
        ) {
            self.calls.push(Call::TexImage2D {
                target,
                level,
                internalformat: internal_format as GLenum,
                width,
                height,
                border,
                format,
                ty,
                pixels: pixels.map(<[u8]>::len),
            });
        }

        fn delete_textures(&mut self, textures: &[GLuint]) {
            self.calls.push(Call::DeleteTextures(textures.to_vec()));
        }

        fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
            self.calls.push(Call::PixelStorei(pname, param));
        }

        fn tex_sub_image_2d(
            &mut self,
            target: GLenum,
            level: GLint,
            x_offset: GLint,
            y_offset: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            ty: GLenum,
            pixels: &[u8],
        ) {
            self.calls.push(Call::TexSubImage2D {
                target,
                level,
                xoffset: x_offset,
                yoffset: y_offset,
                width,
                height,
                format,
                ty,
                pixels: pixels.len(),
            });
        }

        // --- everything the map renderer never calls: forward to NullGl ---
        fn enable(&mut self, cap: GLenum) {
            self.null.enable(cap)
        }
        fn disable(&mut self, cap: GLenum) {
            self.null.disable(cap)
        }
        fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
            self.null.blend_func(sfactor, dfactor)
        }
        fn depth_func(&mut self, func: GLenum) {
            self.null.depth_func(func)
        }
        fn depth_mask(&mut self, flag: GLboolean) {
            self.null.depth_mask(flag)
        }
        fn color_mask(
            &mut self,
            red: GLboolean,
            green: GLboolean,
            blue: GLboolean,
            alpha: GLboolean,
        ) {
            self.null.color_mask(red, green, blue, alpha)
        }
        fn line_width(&mut self, width: GLfloat) {
            self.null.line_width(width)
        }
        fn polygon_offset(&mut self, factor: GLfloat, units: GLfloat) {
            self.null.polygon_offset(factor, units)
        }
        fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.scissor(x, y, width, height)
        }
        fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.viewport(x, y, width, height)
        }
        fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
            self.null.clear_color(red, green, blue, alpha)
        }
        fn clear(&mut self, mask: GLbitfield) {
            self.null.clear(mask)
        }
        fn active_texture(&mut self, texture: GLenum) {
            self.null.active_texture(texture)
        }
        fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: GLfloat) {
            self.null.tex_parameter_f(target, pname, param)
        }
        fn read_pixels(
            &mut self,
            x: GLint,
            y: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            ty: GLenum,
            pixels: &mut [u8],
        ) {
            self.null
                .read_pixels(x, y, width, height, format, ty, pixels)
        }
        fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
            self.null.gen_buffers(buffers)
        }
        fn delete_buffers(&mut self, buffers: &[GLuint]) {
            self.null.delete_buffers(buffers)
        }
        fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
            self.null.bind_buffer(target, buffer)
        }
        fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
            self.null.buffer_data(target, data, usage)
        }
        fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
            self.null.gen_vertex_arrays(arrays)
        }
        fn delete_vertex_arrays(&mut self, arrays: &[GLuint]) {
            self.null.delete_vertex_arrays(arrays)
        }
        fn bind_vertex_array(&mut self, array: GLuint) {
            self.null.bind_vertex_array(array)
        }
        fn enable_vertex_attrib_array(&mut self, index: GLuint) {
            self.null.enable_vertex_attrib_array(index)
        }
        fn vertex_attrib_pointer(
            &mut self,
            index: GLuint,
            size: GLint,
            ty: GLenum,
            normalized: GLboolean,
            stride: GLsizei,
            offset: usize,
        ) {
            self.null
                .vertex_attrib_pointer(index, size, ty, normalized, stride, offset)
        }
        fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
            self.null.draw_elements(mode, count, ty, offset)
        }
        fn gen_queries(&mut self, ids: &mut [GLuint]) {
            self.null.gen_queries(ids)
        }
        fn delete_queries(&mut self, ids: &[GLuint]) {
            self.null.delete_queries(ids)
        }
        fn begin_query(&mut self, target: GLenum, id: GLuint) {
            self.null.begin_query(target, id)
        }
        fn end_query(&mut self, target: GLenum) {
            self.null.end_query(target)
        }
        fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint) {
            self.null.get_query_object_uiv(id, pname, params)
        }
        fn create_shader(&mut self, kind: GLenum) -> GLuint {
            self.null.create_shader(kind)
        }
        fn shader_source(&mut self, shader: GLuint, source: &str) {
            self.null.shader_source(shader, source)
        }
        fn compile_shader(&mut self, shader: GLuint) {
            self.null.compile_shader(shader)
        }
        fn get_shader_iv(&mut self, shader: GLuint, pname: GLenum, params: &mut GLint) {
            self.null.get_shader_iv(shader, pname, params)
        }
        fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: GLuint) {
            self.null.delete_shader(shader)
        }
        fn create_program(&mut self) -> GLuint {
            self.null.create_program()
        }
        fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
            self.null.attach_shader(program, shader)
        }
        fn link_program(&mut self, program: GLuint) {
            self.null.link_program(program)
        }
        fn get_program_iv(&mut self, program: GLuint, pname: GLenum, params: &mut GLint) {
            self.null.get_program_iv(program, pname, params)
        }
        fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: GLuint) {
            self.null.use_program(program)
        }
        fn delete_program(&mut self, program: GLuint) {
            self.null.delete_program(program)
        }
        fn uniform_1f(&mut self, location: GLint, v0: GLfloat) {
            self.null.uniform_1f(location, v0)
        }
        fn uniform_1i(&mut self, location: GLint, v0: GLint) {
            self.null.uniform_1i(location, v0)
        }
        fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat) {
            self.null.uniform_3f(location, v0, v1, v2)
        }
        fn uniform_4f(
            &mut self,
            location: GLint,
            v0: GLfloat,
            v1: GLfloat,
            v2: GLfloat,
            v3: GLfloat,
        ) {
            self.null.uniform_4f(location, v0, v1, v2, v3)
        }
        fn uniform_matrix_4fv(
            &mut self,
            location: GLint,
            count: GLsizei,
            transpose: GLboolean,
            value: &[GLfloat],
        ) {
            self.null
                .uniform_matrix_4fv(location, count, transpose, value)
        }
        fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
            self.null.get_integerv(pname, data)
        }
        fn get_floatv(&mut self, pname: GLenum, data: &mut [GLfloat]) {
            self.null.get_floatv(pname, data)
        }
        fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String> {
            self.null.get_string_i(name, index)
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
        let mut mesh = MeshBuilder::default();
        append_background(&mut mesh);
        let mesh = recorded(&mesh);

        assert_eq!(
            mesh.quads,
            vec![Quad {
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
        let mut mesh = MeshBuilder::default();
        append_face(&mut mesh);
        let mesh = recorded(&mesh);

        assert_eq!(
            mesh.quads,
            vec![Quad {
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
        let mut mesh = MeshBuilder::default();
        append_markers(
            &mut mesh,
            &[Marker {
                icon: 5,
                x: 2,
                z: -4,
                rotation: 4,
            }],
        );
        let mesh = recorded(&mesh);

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

    fn fixed_font() -> Font {
        let mut char_width = [5u8; 256];
        char_width[usize::from(b' ')] = 3;
        Font {
            texture: 0,
            char_width,
        }
    }

    #[test]
    fn append_label_advances_by_each_glyphs_width() {
        let mut mesh = MeshBuilder::default();
        append_label(&mut mesh, &fixed_font(), b"a b");
        let mesh = recorded(&mesh);

        assert_eq!(mesh.quads.len(), 3);
        let first = Font::glyph_uv(b'a');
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
