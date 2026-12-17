//! Port of `src/render/Font.zig`.
//!
//! The GL entry points come from the workspace [`rosebed_gl`] crate, the glyph
//! UVs from [`rosebed_atlas`] and the anaglyph tint from
//! [`rosebed_weather_render`]. Decoding the PNG goes through the [`Sdl`] seam:
//! the `sdl-runtime` feature provides the real `rosebed-sdl3` surface source,
//! the default build leaves it to the caller (tests inject mocks).

use std::fmt;

use rosebed_gl::constants::{
    CLAMP_TO_EDGE, NEAREST, RGBA, RGBA8, TEXTURE_2D, TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER,
    TEXTURE_WRAP_S, TEXTURE_WRAP_T, UNSIGNED_BYTE,
};
use rosebed_gl::{Gl, GLint, GLsizei, GLuint};
use rosebed_sdl3::surface::PixelFormat;
use rosebed_weather_render::anaglyph;

/// `Atlas.Uv`: the real `rosebed-atlas` port.
pub use rosebed_atlas::atlas::Uv;

const COLS_PER_ROW: usize = 16;

// The SDL surface seam. `Font.zig` builds an `IoStream` from the PNG bytes and
// hands it to `Surface.initFromPngIo`; only that combined entry point is
// extracted here, plus the surface methods the loader calls afterwards.
// `PixelFormat` is already the real `rosebed_sdl3` type. The default build has
// no SDL, so callers inject an implementation (tests use mocks); with the
// `sdl-runtime` feature [`Sdl3`] decodes through the real
// `rosebed_sdl3::surface::Surface` (via rosebed-atlas's adapter).
pub trait Sdl {
    fn init_from_png_io(
        &mut self,
        data: &[u8],
        close_io: bool,
    ) -> Result<Box<dyn Surface>, SdlError>;
}

/// `sdl3.surface.Surface`, reduced to the methods `Font.zig` uses.
pub trait Surface {
    fn convert_format(&self, format: PixelFormat) -> Result<Box<dyn Surface>, SdlError>;
    fn get_width(&self) -> usize;
    fn get_height(&self) -> usize;
    fn get_pixels(&mut self) -> Option<&mut [u8]>;
    fn deinit(&mut self);
}

/// An `sdl3` error entry. The real error set lives in `rosebed_sdl3::Error`,
/// but this seam mirrors the Zig surface API shape, so it keeps an opaque
/// message type of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdlError {
    pub message: String,
}

impl SdlError {
    pub fn new(message: impl Into<String>) -> SdlError {
        SdlError {
            message: message.into(),
        }
    }
}

impl fmt::Display for SdlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SdlError {}

/// The error set of `Font.load`: `error.SurfaceNotAccessible` plus whatever
/// `sdl3` propagates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// `error.SurfaceNotAccessible`.
    SurfaceNotAccessible,
    /// An `sdl3` error propagated by `try`.
    Sdl(SdlError),
}

impl From<SdlError> for FontError {
    fn from(error: SdlError) -> FontError {
        FontError::Sdl(error)
    }
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontError::SurfaceNotAccessible => f.write_str("surface not accessible"),
            FontError::Sdl(error) => write!(f, "sdl error: {error}"),
        }
    }
}

impl std::error::Error for FontError {}

/// The real SDL surface source: decodes PNGs through
/// `rosebed_sdl3::surface::Surface`, reusing rosebed-atlas's shared adapter
/// (the same one the atlas and texture loaders use).
#[cfg(feature = "sdl-runtime")]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sdl3;

#[cfg(feature = "sdl-runtime")]
struct AtlasSurface(rosebed_atlas::atlas::Surface);

#[cfg(feature = "sdl-runtime")]
impl Surface for AtlasSurface {
    fn convert_format(&self, format: PixelFormat) -> Result<Box<dyn Surface>, SdlError> {
        let converted = self
            .0
            .convert_format(format)
            .map_err(|error| SdlError::new(error.to_string()))?;
        Ok(Box::new(AtlasSurface(converted)))
    }

    fn get_width(&self) -> usize {
        self.0.get_width() as usize
    }

    fn get_height(&self) -> usize {
        self.0.get_height() as usize
    }

    fn get_pixels(&mut self) -> Option<&mut [u8]> {
        self.0.get_pixels()
    }

    fn deinit(&mut self) {}
}

#[cfg(feature = "sdl-runtime")]
impl Sdl for Sdl3 {
    fn init_from_png_io(
        &mut self,
        data: &[u8],
        _close_io: bool,
    ) -> Result<Box<dyn Surface>, SdlError> {
        use rosebed_atlas::atlas::SurfaceSource as _;
        let mut source = rosebed_atlas::atlas::Sdl3SurfaceSource;
        let surface = source
            .init_from_png_io(data)
            .map_err(|error| SdlError::new(error.to_string()))?;
        Ok(Box::new(AtlasSurface(surface)))
    }
}

fn scan_char_width(pixels: &[u8], tex_width: usize, c: usize) -> u8 {
    let col0 = (c % COLS_PER_ROW) * 8;
    let row0 = (c / COLS_PER_ROW) * 8;

    let mut rightmost: i32 = -1;
    let mut x: i32 = 7;
    while x >= 0 {
        let mut lit = false;
        for y in 0..8 {
            let px = col0 + x as usize;
            let py = row0 + y;
            let idx = (py * tex_width + px) * 4;
            if pixels[idx + 3] > 0 {
                lit = true;
                break;
            }
        }
        if lit {
            rightmost = x;
            break;
        }
        x -= 1;
    }
    if c == usize::from(b' ') {
        rightmost = 2;
    }
    (rightmost + 2) as u8
}

/// The 8x8 glyphs of an ASCII bitmap font, uploaded as one RGBA texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    pub texture: GLuint,
    pub char_width: [u8; 256],
}

impl Font {
    pub const GLYPH_SIZE: f32 = 8.0;
    pub const GLYPH_DRAW_SIZE: f32 = 7.99;
    pub const TEXTURE_SIZE: f32 = 128.0;

    /// `Font.load`: decode the PNG, measure every glyph, tint the pixels for
    /// anaglyph mode and upload the texture.
    pub fn load(
        gl: &mut dyn Gl,
        sdl: &mut dyn Sdl,
        data: &[u8],
        desaturate: bool,
    ) -> Result<Font, FontError> {
        let mut surface = sdl.init_from_png_io(data, true)?;
        let mut converted = match surface.convert_format(PixelFormat::RGBA32) {
            Ok(converted) => converted,
            Err(error) => {
                surface.deinit();
                return Err(error.into());
            }
        };

        // The Zig `defer converted.deinit()` / `defer surface.deinit()` run on
        // every return, including errors.
        let font = upload(gl, converted.as_mut(), desaturate);

        converted.deinit();
        surface.deinit();
        font
    }

    /// `Font.bind`.
    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(TEXTURE_2D, self.texture);
    }

    /// `Font.deinit`.
    pub fn deinit(&self, gl: &mut dyn Gl) {
        gl.delete_textures(&[self.texture]);
    }

    /// `Font.glyphUv`.
    pub fn glyph_uv(c: u8) -> Uv {
        let col = f32::from(c % COLS_PER_ROW as u8);
        let row = f32::from(c / COLS_PER_ROW as u8);
        Uv {
            u0: col * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            v0: row * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            u1: (col * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
            v1: (row * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
        }
    }

    /// `Font.stringWidth`.
    pub fn string_width(&self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[usize::from(c)]);
        }
        total
    }
}

fn upload(
    gl: &mut dyn Gl,
    converted: &mut dyn Surface,
    desaturate: bool,
) -> Result<Font, FontError> {
    let width_usize = converted.get_width();
    let width = GLsizei::try_from(width_usize).expect("surface width exceeds GLsizei");
    let height = GLsizei::try_from(converted.get_height()).expect("surface height exceeds GLsizei");
    let pixels = converted
        .get_pixels()
        .ok_or(FontError::SurfaceNotAccessible)?;

    let mut char_width = [0u8; 256];
    for c in 0..256 {
        char_width[c] = scan_char_width(pixels, width_usize, c);
    }
    anaglyph::pixels(desaturate, &mut *pixels);

    let mut texture: GLuint = 0;
    gl.gen_textures(std::slice::from_mut(&mut texture));
    gl.bind_texture(TEXTURE_2D, texture);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE as GLint);
    gl.tex_image_2d(
        TEXTURE_2D,
        0,
        RGBA8 as GLint,
        width,
        height,
        0,
        RGBA,
        UNSIGNED_BYTE,
        Some(&*pixels),
    );

    Ok(Font {
        texture,
        char_width,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use rosebed_gl::constants::{
        RGBA, TEXTURE_2D, TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER, TEXTURE_WRAP_S, TEXTURE_WRAP_T,
        UNSIGNED_BYTE,
    };
    use rosebed_gl::{Gl, NullGl, GLenum, GLint, GLsizei, GLuint};

    use super::*;

    // `texParameteri` takes the tokens as GLint, so the recorded parameters are
    // compared in that type.
    const NEAREST: GLint = rosebed_gl::constants::NEAREST as GLint;
    const CLAMP_TO_EDGE: GLint = rosebed_gl::constants::CLAMP_TO_EDGE as GLint;
    const RGBA8: GLint = rosebed_gl::constants::RGBA8 as GLint;
    // The ported test expressions keep the font's original alias spelling.
    type GlSizei = GLsizei;

    const TEX_WIDTH: usize = 128;

    fn blank_pixels() -> Vec<u8> {
        vec![0; TEX_WIDTH * TEX_WIDTH * 4]
    }

    fn set_alpha(pixels: &mut [u8], x: usize, y: usize, alpha: u8) {
        pixels[(y * TEX_WIDTH + x) * 4 + 3] = alpha;
    }

    /// Records the GL calls the font makes and delegates everything else to
    /// [`NullGl`].
    #[derive(Default)]
    struct MockGl {
        null: NullGl,
        next_texture: GLuint,
        texture_params: Vec<(GLenum, GLenum, GLint)>,
        bound: Vec<GLuint>,
        uploaded: Vec<(GLsizei, GLsizei, Vec<u8>)>,
        deleted: Vec<GLuint>,
    }

    impl Gl for MockGl {
        // --- the calls the font makes, recorded ---------------------------
        fn gen_textures(&mut self, textures: &mut [GLuint]) {
            for texture in textures {
                self.next_texture += 1;
                *texture = self.next_texture;
            }
        }

        fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
            self.null.bind_texture(target, texture);
            self.bound.push(texture);
        }

        fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
            self.texture_params.push((target, pname, param));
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
            assert_eq!(TEXTURE_2D, target);
            assert_eq!(0, level);
            assert_eq!(RGBA8, internal_format);
            assert_eq!(0, border);
            assert_eq!(RGBA, format);
            assert_eq!(UNSIGNED_BYTE, ty);
            self.uploaded
                .push((width, height, pixels.expect("font uploads pixels").to_vec()));
        }

        fn delete_textures(&mut self, textures: &[GLuint]) {
            self.deleted.extend_from_slice(textures);
        }

        // --- the rest of the trait: no-ops the tests never reach ----------
        fn enable(&mut self, cap: GLenum) { self.null.enable(cap) }
        fn disable(&mut self, cap: GLenum) { self.null.disable(cap) }
        fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
            self.null.blend_func(sfactor, dfactor)
        }
        fn depth_func(&mut self, func: GLenum) { self.null.depth_func(func) }
        fn depth_mask(&mut self, flag: rosebed_gl::GLboolean) { self.null.depth_mask(flag) }
        fn color_mask(
            &mut self,
            red: rosebed_gl::GLboolean,
            green: rosebed_gl::GLboolean,
            blue: rosebed_gl::GLboolean,
            alpha: rosebed_gl::GLboolean,
        ) {
            self.null.color_mask(red, green, blue, alpha)
        }
        fn line_width(&mut self, width: rosebed_gl::GLfloat) { self.null.line_width(width) }
        fn polygon_offset(&mut self, factor: rosebed_gl::GLfloat, units: rosebed_gl::GLfloat) {
            self.null.polygon_offset(factor, units)
        }
        fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.scissor(x, y, width, height)
        }
        fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.viewport(x, y, width, height)
        }
        fn clear_color(
            &mut self,
            red: rosebed_gl::GLfloat,
            green: rosebed_gl::GLfloat,
            blue: rosebed_gl::GLfloat,
            alpha: rosebed_gl::GLfloat,
        ) {
            self.null.clear_color(red, green, blue, alpha)
        }
        fn clear(&mut self, mask: rosebed_gl::GLbitfield) { self.null.clear(mask) }
        fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
            self.null.pixel_store_i(pname, param)
        }
        fn active_texture(&mut self, texture: GLenum) { self.null.active_texture(texture) }
        fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: rosebed_gl::GLfloat) {
            self.null.tex_parameter_f(target, pname, param)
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
            self.null.tex_sub_image_2d(
                target, level, x_offset, y_offset, width, height, format, ty, pixels,
            )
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
            self.null.read_pixels(x, y, width, height, format, ty, pixels)
        }
        fn gen_buffers(&mut self, buffers: &mut [GLuint]) { self.null.gen_buffers(buffers) }
        fn delete_buffers(&mut self, buffers: &[GLuint]) { self.null.delete_buffers(buffers) }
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
            normalized: rosebed_gl::GLboolean,
            stride: GLsizei,
            offset: usize,
        ) {
            self.null
                .vertex_attrib_pointer(index, size, ty, normalized, stride, offset)
        }
        fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
            self.null.draw_elements(mode, count, ty, offset)
        }
        fn gen_queries(&mut self, ids: &mut [GLuint]) { self.null.gen_queries(ids) }
        fn delete_queries(&mut self, ids: &[GLuint]) { self.null.delete_queries(ids) }
        fn begin_query(&mut self, target: GLenum, id: GLuint) {
            self.null.begin_query(target, id)
        }
        fn end_query(&mut self, target: GLenum) { self.null.end_query(target) }
        fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint) {
            self.null.get_query_object_uiv(id, pname, params)
        }
        fn create_shader(&mut self, kind: GLenum) -> GLuint { self.null.create_shader(kind) }
        fn shader_source(&mut self, shader: GLuint, source: &str) {
            self.null.shader_source(shader, source)
        }
        fn compile_shader(&mut self, shader: GLuint) { self.null.compile_shader(shader) }
        fn get_shader_iv(&mut self, shader: GLuint, pname: GLenum, params: &mut GLint) {
            self.null.get_shader_iv(shader, pname, params)
        }
        fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: GLuint) { self.null.delete_shader(shader) }
        fn create_program(&mut self) -> GLuint { self.null.create_program() }
        fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
            self.null.attach_shader(program, shader)
        }
        fn link_program(&mut self, program: GLuint) { self.null.link_program(program) }
        fn get_program_iv(&mut self, program: GLuint, pname: GLenum, params: &mut GLint) {
            self.null.get_program_iv(program, pname, params)
        }
        fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: GLuint) { self.null.use_program(program) }
        fn delete_program(&mut self, program: GLuint) { self.null.delete_program(program) }
        fn uniform_1f(&mut self, location: GLint, v0: rosebed_gl::GLfloat) {
            self.null.uniform_1f(location, v0)
        }
        fn uniform_1i(&mut self, location: GLint, v0: GLint) {
            self.null.uniform_1i(location, v0)
        }
        fn uniform_3f(
            &mut self,
            location: GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_3f(location, v0, v1, v2)
        }
        fn uniform_4f(
            &mut self,
            location: GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
            v3: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_4f(location, v0, v1, v2, v3)
        }
        fn uniform_matrix_4fv(
            &mut self,
            location: GLint,
            count: GLsizei,
            transpose: rosebed_gl::GLboolean,
            value: &[rosebed_gl::GLfloat],
        ) {
            self.null.uniform_matrix_4fv(location, count, transpose, value)
        }
        fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
            self.null.get_integerv(pname, data)
        }
        fn get_floatv(&mut self, pname: GLenum, data: &mut [rosebed_gl::GLfloat]) {
            self.null.get_floatv(pname, data)
        }
        fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String> {
            self.null.get_string_i(name, index)
        }
    }

    struct MockSurface {
        width: usize,
        height: usize,
        pixels: Option<Vec<u8>>,
        deinits: Rc<Cell<u32>>,
    }

    impl Surface for MockSurface {
        fn convert_format(&self, format: PixelFormat) -> Result<Box<dyn Surface>, SdlError> {
            assert_eq!(PixelFormat::RGBA32, format);
            Ok(Box::new(MockSurface {
                width: self.width,
                height: self.height,
                pixels: self.pixels.clone(),
                deinits: Rc::clone(&self.deinits),
            }))
        }

        fn get_width(&self) -> usize {
            self.width
        }

        fn get_height(&self) -> usize {
            self.height
        }

        fn get_pixels(&mut self) -> Option<&mut [u8]> {
            self.pixels.as_mut().map(|pixels| pixels.as_mut_slice())
        }

        fn deinit(&mut self) {
            self.deinits.set(self.deinits.get() + 1);
        }
    }

    struct MockSdl {
        width: usize,
        height: usize,
        pixels: Option<Vec<u8>>,
        deinits: Rc<Cell<u32>>,
    }

    impl MockSdl {
        fn new(pixels: Vec<u8>) -> (MockSdl, Rc<Cell<u32>>) {
            let deinits = Rc::new(Cell::new(0));
            (
                MockSdl {
                    width: TEX_WIDTH,
                    height: TEX_WIDTH,
                    pixels: Some(pixels),
                    deinits: Rc::clone(&deinits),
                },
                deinits,
            )
        }
    }

    impl Sdl for MockSdl {
        fn init_from_png_io(
            &mut self,
            data: &[u8],
            close_io: bool,
        ) -> Result<Box<dyn Surface>, SdlError> {
            assert_eq!(b"png", data);
            assert!(close_io);
            Ok(Box::new(MockSurface {
                width: self.width,
                height: self.height,
                pixels: self.pixels.clone(),
                deinits: Rc::clone(&self.deinits),
            }))
        }
    }

    #[test]
    fn scan_char_width_finds_the_rightmost_lit_column_and_rounds_up() {
        let mut pixels = blank_pixels();
        // 'A' is char 65: column 1, row 4 of the 16x16 glyph grid.
        set_alpha(&mut pixels, 8 + 5, 32, 200);
        assert_eq!(7, scan_char_width(&pixels, TEX_WIDTH, usize::from(b'A')));
        // A glyph with nothing lit still reserves the left padding.
        assert_eq!(1, scan_char_width(&pixels, TEX_WIDTH, usize::from(b'B')));
        // The space is special-cased to a fixed width.
        assert_eq!(4, scan_char_width(&pixels, TEX_WIDTH, usize::from(b' ')));
    }

    #[test]
    fn glyph_uv_maps_the_character_grid_into_the_texture() {
        let uv = Font::glyph_uv(b'A');
        assert_eq!(8.0f32 / 128.0, uv.u0);
        assert_eq!(32.0f32 / 128.0, uv.v0);
        assert_eq!((8.0f32 + Font::GLYPH_DRAW_SIZE) / 128.0, uv.u1);
        assert_eq!((32.0f32 + Font::GLYPH_DRAW_SIZE) / 128.0, uv.v1);

        let space = Font::glyph_uv(b' ');
        assert_eq!(0.0, space.u0);
        assert_eq!(16.0f32 / 128.0, space.v0);
    }

    #[test]
    fn string_width_sums_the_per_character_advances() {
        let mut font = Font {
            texture: 0,
            char_width: [6; 256],
        };
        font.char_width[usize::from(b'i')] = 2;
        font.char_width[usize::from(b'm')] = 7;

        assert_eq!(18, font.string_width(b"abc"));
        assert_eq!(9, font.string_width(b"im"));
        assert_eq!(0, font.string_width(b""));
    }

    #[test]
    fn load_scans_the_glyph_grid_uploads_a_nearest_clamped_texture_and_releases_the_surfaces() {
        let mut pixels = blank_pixels();
        set_alpha(&mut pixels, 5, 0, 255);
        let (mut sdl, deinits) = MockSdl::new(pixels);
        let mut gl = MockGl::default();

        let font = Font::load(&mut gl, &mut sdl, b"png", false).unwrap();

        assert_eq!(1, font.texture);
        assert_eq!(7, font.char_width[0]);
        assert_eq!(4, font.char_width[usize::from(b' ')]);
        assert_eq!(
            vec![
                (TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST),
                (TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST),
                (TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ],
            gl.texture_params
        );
        assert_eq!(vec![1], gl.bound);
        assert_eq!(1, gl.uploaded.len());
        assert_eq!(TEX_WIDTH as GlSizei, gl.uploaded[0].0);
        assert_eq!(TEX_WIDTH as GlSizei, gl.uploaded[0].1);
        assert_eq!(2, deinits.get());
    }

    #[test]
    fn load_leaves_pixels_alone_without_desaturation() {
        let mut pixels = blank_pixels();
        pixels[0..4].copy_from_slice(&[200, 100, 50, 255]);
        let (mut sdl, _) = MockSdl::new(pixels);
        let mut gl = MockGl::default();

        Font::load(&mut gl, &mut sdl, b"png", false).unwrap();

        assert_eq!(&[200, 100, 50, 255], &gl.uploaded[0].2[0..4]);
    }

    #[test]
    fn load_tints_the_uploaded_pixels_when_desaturation_is_on() {
        let mut pixels = blank_pixels();
        pixels[0..4].copy_from_slice(&[200, 100, 50, 255]);
        let (mut sdl, _) = MockSdl::new(pixels);
        let mut gl = MockGl::default();

        Font::load(&mut gl, &mut sdl, b"png", true).unwrap();

        assert_eq!(&[124, 130, 95, 255], &gl.uploaded[0].2[0..4]);
    }

    #[test]
    fn an_inaccessible_surface_is_reported_after_both_surfaces_are_released() {
        let (mut sdl, deinits) = MockSdl::new(blank_pixels());
        // The converted surface cannot hand out its pixels.
        sdl.pixels = None;
        let mut gl = MockGl::default();

        let font = Font::load(&mut gl, &mut sdl, b"png", false);

        assert_eq!(Err(FontError::SurfaceNotAccessible), font);
        assert_eq!(2, deinits.get());
        assert!(gl.texture_params.is_empty());
    }

    struct FailingSurface {
        deinits: Rc<Cell<u32>>,
    }

    impl Surface for FailingSurface {
        fn convert_format(&self, _format: PixelFormat) -> Result<Box<dyn Surface>, SdlError> {
            Err(SdlError::new("convert failed"))
        }

        fn get_width(&self) -> usize {
            0
        }

        fn get_height(&self) -> usize {
            0
        }

        fn get_pixels(&mut self) -> Option<&mut [u8]> {
            None
        }

        fn deinit(&mut self) {
            self.deinits.set(self.deinits.get() + 1);
        }
    }

    struct FailingSdl {
        deinits: Rc<Cell<u32>>,
    }

    impl Sdl for FailingSdl {
        fn init_from_png_io(
            &mut self,
            _data: &[u8],
            _close_io: bool,
        ) -> Result<Box<dyn Surface>, SdlError> {
            Ok(Box::new(FailingSurface {
                deinits: Rc::clone(&self.deinits),
            }))
        }
    }

    #[test]
    fn a_failed_conversion_is_propagated_after_the_source_surface_is_released() {
        let deinits = Rc::new(Cell::new(0));
        let mut sdl = FailingSdl {
            deinits: Rc::clone(&deinits),
        };
        let mut gl = MockGl::default();

        let font = Font::load(&mut gl, &mut sdl, b"png", false);

        assert_eq!(Err(FontError::Sdl(SdlError::new("convert failed"))), font);
        assert_eq!(1, deinits.get());
        assert!(gl.texture_params.is_empty());
    }

    #[test]
    fn bind_and_deinit_forward_to_the_texture_handle() {
        let font = Font {
            texture: 42,
            char_width: [0; 256],
        };
        let mut gl = MockGl::default();

        font.bind(&mut gl);
        font.deinit(&mut gl);

        assert_eq!(vec![42], gl.bound);
        assert_eq!(vec![42], gl.deleted);
    }
}
