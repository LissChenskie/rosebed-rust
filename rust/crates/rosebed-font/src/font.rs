//! Port of `src/render/Font.zig`.
//!
//! The original talks to the generated `gl` OpenGL bindings and to `sdl3` for
//! PNG decoding. Neither is ported yet, so the entry points the font actually
//! calls sit behind the [`Gl`] and [`Sdl`]/[`Surface`] traits, keeping the same
//! names in snake_case. `Atlas.Uv` and `anaglyph.pixels` are shimmed locally
//! too.

use std::fmt;

/// `gl.uint`: GLuint.
pub type GlUint = u32;
/// `gl.int`: GLint.
pub type GlInt = i32;
/// `gl.sizei`: GLsizei.
pub type GlSizei = i32;
/// `gl.@"enum"`: GLenum.
pub type GlEnum = u32;

/// `gl.TEXTURE_2D`.
pub const TEXTURE_2D: GlEnum = 0x0DE1;
/// `gl.TEXTURE_MIN_FILTER`.
pub const TEXTURE_MIN_FILTER: GlEnum = 0x2801;
/// `gl.TEXTURE_MAG_FILTER`.
pub const TEXTURE_MAG_FILTER: GlEnum = 0x2800;
/// `gl.TEXTURE_WRAP_S`.
pub const TEXTURE_WRAP_S: GlEnum = 0x2802;
/// `gl.TEXTURE_WRAP_T`.
pub const TEXTURE_WRAP_T: GlEnum = 0x2803;
/// `gl.NEAREST`.
pub const NEAREST: GlInt = 0x2600;
/// `gl.CLAMP_TO_EDGE`.
pub const CLAMP_TO_EDGE: GlInt = 0x812F;
/// `gl.RGBA8`.
pub const RGBA8: GlInt = 0x8058;
/// `gl.RGBA`.
pub const RGBA: GlEnum = 0x1908;
/// `gl.UNSIGNED_BYTE`.
pub const UNSIGNED_BYTE: GlEnum = 0x1401;

const COLS_PER_ROW: usize = 16;

// PORT-STUB: the `gl` OpenGL bindings are external and not ported. This trait
// extracts exactly the GL entry points `Font.zig` calls, with the same names
// in snake_case. A real implementation arrives with the Rust gl crate.
pub trait Gl {
    fn gen_textures(&mut self, textures: &mut [GlUint]);
    fn bind_texture(&mut self, target: GlEnum, texture: GlUint);
    fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: GlInt);
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        &mut self,
        target: GlEnum,
        level: GlInt,
        internal_format: GlInt,
        width: GlSizei,
        height: GlSizei,
        border: GlInt,
        format: GlEnum,
        kind: GlEnum,
        pixels: &[u8],
    );
    fn delete_textures(&mut self, textures: &[GlUint]);
}

// PORT-STUB: the `sdl3` bindings are external and not ported. `Font.zig`
// builds an `IoStream` from the PNG bytes and hands it to
// `Surface.initFromPngIo`; only that combined entry point is extracted here,
// plus the surface methods the loader calls afterwards.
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

/// `sdl3`'s pixel format enum, reduced to the one variant the loader asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// `SDL_PIXELFORMAT_ARRAY_RGBA32` (`.array_rgba_32`).
    ArrayRgba32,
}

/// PORT-STUB: `sdl3` error entries. The real error set is not ported, so an
/// opaque message stands in for it.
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

// PORT-STUB: `Atlas.Uv` from `src/render/Atlas.zig`, which is being ported
// separately. `Font.glyphUv` only needs the four texture coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

// PORT-STUB: `anaglyph.pixels` from `src/render/anaglyph.zig`, which is being
// ported separately. `Font.load` only calls this entry point; the tint math is
// mirrored here from the original so desaturation behaves identically.
pub fn anaglyph_pixels(enabled: bool, rgba: &mut [u8]) {
    if !enabled {
        return;
    }
    let mut offset = 0;
    while offset + 4 <= rgba.len() {
        let r = u32::from(rgba[offset]);
        let g = u32::from(rgba[offset + 1]);
        let b = u32::from(rgba[offset + 2]);
        rgba[offset] = ((r * 30 + g * 59 + b * 11) / 100) as u8;
        rgba[offset + 1] = ((r * 30 + g * 70) / 100) as u8;
        rgba[offset + 2] = ((r * 30 + b * 70) / 100) as u8;
        offset += 4;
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
    pub texture: GlUint,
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
        let mut converted = match surface.convert_format(PixelFormat::ArrayRgba32) {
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
    let width = GlSizei::try_from(width_usize).expect("surface width exceeds GLsizei");
    let height = GlSizei::try_from(converted.get_height()).expect("surface height exceeds GLsizei");
    let pixels = converted
        .get_pixels()
        .ok_or(FontError::SurfaceNotAccessible)?;

    let mut char_width = [0u8; 256];
    for c in 0..256 {
        char_width[c] = scan_char_width(pixels, width_usize, c);
    }
    anaglyph_pixels(desaturate, &mut *pixels);

    let mut texture: GlUint = 0;
    gl.gen_textures(std::slice::from_mut(&mut texture));
    gl.bind_texture(TEXTURE_2D, texture);
    gl.tex_parameteri(TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST);
    gl.tex_parameteri(TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST);
    gl.tex_parameteri(TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE);
    gl.tex_parameteri(TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
    gl.tex_image_2d(
        TEXTURE_2D,
        0,
        RGBA8,
        width,
        height,
        0,
        RGBA,
        UNSIGNED_BYTE,
        pixels,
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

    use super::*;

    const TEX_WIDTH: usize = 128;

    fn blank_pixels() -> Vec<u8> {
        vec![0; TEX_WIDTH * TEX_WIDTH * 4]
    }

    fn set_alpha(pixels: &mut [u8], x: usize, y: usize, alpha: u8) {
        pixels[(y * TEX_WIDTH + x) * 4 + 3] = alpha;
    }

    #[derive(Default)]
    struct MockGl {
        next_texture: GlUint,
        texture_params: Vec<(GlEnum, GlEnum, GlInt)>,
        bound: Vec<GlUint>,
        uploaded: Vec<(GlSizei, GlSizei, Vec<u8>)>,
        deleted: Vec<GlUint>,
    }

    impl Gl for MockGl {
        fn gen_textures(&mut self, textures: &mut [GlUint]) {
            for texture in textures {
                self.next_texture += 1;
                *texture = self.next_texture;
            }
        }

        fn bind_texture(&mut self, _target: GlEnum, texture: GlUint) {
            self.bound.push(texture);
        }

        fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
            self.texture_params.push((target, pname, param));
        }

        fn tex_image_2d(
            &mut self,
            target: GlEnum,
            level: GlInt,
            internal_format: GlInt,
            width: GlSizei,
            height: GlSizei,
            border: GlInt,
            format: GlEnum,
            kind: GlEnum,
            pixels: &[u8],
        ) {
            assert_eq!(TEXTURE_2D, target);
            assert_eq!(0, level);
            assert_eq!(RGBA8, internal_format);
            assert_eq!(0, border);
            assert_eq!(RGBA, format);
            assert_eq!(UNSIGNED_BYTE, kind);
            self.uploaded.push((width, height, pixels.to_vec()));
        }

        fn delete_textures(&mut self, textures: &[GlUint]) {
            self.deleted.extend_from_slice(textures);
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
            assert_eq!(PixelFormat::ArrayRgba32, format);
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
