//! Port of `src/render/Atlas.zig`.
//!
//! One texture holds a 16x16 grid of 16x16 tiles. The atlas remembers which
//! tiles were entirely transparent when it was loaded and hands them out with
//! [`Atlas::claim_tile`], and it can build a mip chain that averages colour by
//! coverage so cut-out edges never darken.
//!
//! The GL entry points come from the workspace [`rosebed_gl`] crate ([`Gl`]
//! plus [`rosebed_gl::constants`]) and the anaglyph tint from
//! [`rosebed_weather_render::anaglyph`]. The SDL surface stays a thin local
//! adapter over [`rosebed_sdl3::surface::PixelFormat`]: with the `sdl-runtime`
//! feature [`init_from_png_io`] decodes through the real
//! `rosebed_sdl3::surface::Surface`, while the default no-link test build keeps
//! the stub that reports [`AtlasError::PngDecodeUnavailable`].

use std::sync::OnceLock;

use rosebed_gl::constants::{
    CLAMP_TO_EDGE, EXTENSIONS, LINEAR, MAX_TEXTURE_MAX_ANISOTROPY_EXT, NEAREST,
    NEAREST_MIPMAP_LINEAR, NUM_EXTENSIONS, REPEAT, RGBA, RGBA8, TEXTURE_2D, TEXTURE_MAG_FILTER,
    TEXTURE_MAX_ANISOTROPY_EXT, TEXTURE_MAX_LEVEL, TEXTURE_MIN_FILTER, TEXTURE_WRAP_S,
    TEXTURE_WRAP_T, UNSIGNED_BYTE,
};
use rosebed_gl::{GLenum, GLint, GLsizei, GLuint, Gl};
use rosebed_sdl3::surface::PixelFormat;
use rosebed_weather_render::anaglyph;

pub const TILES_PER_ROW: usize = 16;
pub const TILE_PIXELS: usize = 16;
pub const TILE_COUNT: usize = TILES_PER_ROW * TILES_PER_ROW;

/// `std.bit_set.Static(tile_count)`: a fixed 256-bit set, one bit per tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSet {
    words: [u64; TILE_COUNT / 64],
}

impl TileSet {
    /// `TileSet.empty`.
    pub const EMPTY: TileSet = TileSet {
        words: [0; TILE_COUNT / 64],
    };

    pub fn set(&mut self, index: usize) {
        assert!(index < TILE_COUNT);
        self.words[index / 64] |= 1 << (index % 64);
    }

    pub fn unset(&mut self, index: usize) {
        assert!(index < TILE_COUNT);
        self.words[index / 64] &= !(1 << (index % 64));
    }

    pub fn is_set(&self, index: usize) -> bool {
        assert!(index < TILE_COUNT);
        self.words[index / 64] & (1 << (index % 64)) != 0
    }

    pub fn count(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    pub fn find_first_set(&self) -> Option<usize> {
        for (index, word) in self.words.iter().enumerate() {
            if *word != 0 {
                return Some(index * 64 + word.trailing_zeros() as usize);
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atlas {
    pub texture: GLuint,
    pub free_tiles: TileSet,
    pub mip_levels: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filtering {
    pub mipmaps: bool,
    pub anisotropy: f32,
}

impl Default for Filtering {
    fn default() -> Self {
        Filtering {
            mipmaps: false,
            anisotropy: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasError {
    SurfaceNotAccessible,
    /// The surface is not in the RGBA32 layout the atlas uploads.
    UnsupportedPixelFormat,
    /// PNG decoding needs `rosebed_sdl3::surface::Surface`, which is gated
    /// behind rosebed-sdl3's `runtime` feature: enable `sdl-runtime` to decode.
    PngDecodeUnavailable,
    /// SDL could not decode the PNG (only produced with `sdl-runtime`).
    PngDecodeFailed,
}

impl std::fmt::Display for AtlasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AtlasError::SurfaceNotAccessible => f.write_str("surface not accessible"),
            AtlasError::UnsupportedPixelFormat => f.write_str("unsupported pixel format"),
            AtlasError::PngDecodeUnavailable => {
                f.write_str("png decoding requires the sdl3 runtime feature")
            }
            AtlasError::PngDecodeFailed => f.write_str("png decoding failed"),
        }
    }
}

impl std::error::Error for AtlasError {}

// The SDL-facing adapter used by the atlas pipeline. It always owns exactly
// the decoded RGBA32 pixels the atlas consumes: with the `sdl-runtime` feature
// [`init_from_png_io`] fills it from the real `rosebed_sdl3::surface::Surface`,
// without it the no-link build keeps the stub and callers inject pixels through
// [`Surface::from_rgba32`]. The format type is already the sdl3 crate's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surface {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Surface {
    /// An already-converted RGBA32 surface: the shape
    /// `initFromPngIo` + `convertFormat(.array_rgba_32)` produces.
    pub fn from_rgba32(width: u32, height: u32, pixels: Vec<u8>) -> Surface {
        assert_eq!(
            pixels.len(),
            width as usize * height as usize * 4,
            "rgba32 surface size"
        );
        Surface {
            width,
            height,
            pixels,
        }
    }

    /// `Surface.convertFormat(.array_rgba_32)`.
    pub fn convert_format(&self, format: PixelFormat) -> Result<Surface, AtlasError> {
        if format == PixelFormat::RGBA32 {
            Ok(self.clone())
        } else {
            Err(AtlasError::UnsupportedPixelFormat)
        }
    }

    /// `Surface.getWidth`.
    pub fn get_width(&self) -> u32 {
        self.width
    }

    /// `Surface.getHeight`.
    pub fn get_height(&self) -> u32 {
        self.height
    }

    /// `Surface.getPixels`. The binding hands back a mutable slice because
    /// callers such as the anaglyph tint rewrite it in place.
    pub fn get_pixels(&mut self) -> Option<&mut [u8]> {
        Some(&mut self.pixels)
    }

    /// `Surface.deinit`: the pixels are owned and freed on drop.
    pub fn deinit(self) {}
}

/// `Surface.initFromPngIo(try .initFromConstMem(data), true)`.
///
/// With the `sdl-runtime` feature this decodes through the real
/// [`rosebed_sdl3::surface::Surface`] and copies the converted RGBA32 pixels
/// into the owned [`Surface`]; the default no-link build reports
/// [`AtlasError::PngDecodeUnavailable`] and [`Surface::from_rgba32`] feeds
/// already-decoded pixels through the pipeline instead.
pub fn init_from_png_io(data: &[u8]) -> Result<Surface, AtlasError> {
    #[cfg(feature = "sdl-runtime")]
    {
        decode_png(data)
    }
    #[cfg(not(feature = "sdl-runtime"))]
    {
        let _ = data;
        Err(AtlasError::PngDecodeUnavailable)
    }
}

/// Decodes a PNG through SDL and copies the RGBA32 conversion into an owned
/// [`Surface`].
#[cfg(feature = "sdl-runtime")]
fn decode_png(data: &[u8]) -> Result<Surface, AtlasError> {
    use rosebed_sdl3::iostream::Stream;
    use rosebed_sdl3::surface::Surface as SdlSurface;

    // The real surface keeps a pointer into its stream, so hand it a
    // dynamic-memory stream SDL owns instead of borrowing `data` for 'static.
    let stream = Stream::from_dynamic_mem().map_err(|_| AtlasError::PngDecodeFailed)?;
    // SAFETY: the stream is live and `data` is valid for the whole write.
    let written = unsafe {
        sdl3_sys::iostream::SDL_WriteIO(stream.raw(), data.as_ptr().cast(), data.len())
    };
    if written != data.len() {
        return Err(AtlasError::PngDecodeFailed);
    }
    // SAFETY: the stream is live; rewind so the decoder reads from the start.
    let seek = unsafe {
        sdl3_sys::iostream::SDL_SeekIO(stream.raw(), 0, sdl3_sys::iostream::SDL_IO_SEEK_SET)
    };
    if seek < 0 {
        return Err(AtlasError::PngDecodeFailed);
    }

    let decoded = SdlSurface::from_png_io(stream, true).map_err(|_| AtlasError::PngDecodeFailed)?;
    let converted = decoded
        .convert_format(PixelFormat::RGBA32)
        .map_err(|_| AtlasError::PngDecodeFailed)?;
    surface_from_sdl(&converted).ok_or(AtlasError::PngDecodeFailed)
}

/// Copies the pixels of an SDL RGBA32 surface into an owned [`Surface`].
#[cfg(feature = "sdl-runtime")]
fn surface_from_sdl(surface: &rosebed_sdl3::surface::Surface) -> Option<Surface> {
    let raw = surface.raw();
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is a live SDL surface owned by `surface` for the borrow.
    unsafe {
        let locked = sdl3_sys::surface::SDL_MUSTLOCK(raw);
        if locked && !sdl3_sys::surface::SDL_LockSurface(raw) {
            return None;
        }
        let width = (*raw).w.max(0) as u32;
        let height = (*raw).h.max(0) as u32;
        let pitch = (*raw).pitch.max(0) as usize;
        let source = (*raw).pixels.cast::<u8>();
        let row_bytes = width as usize * 4;
        let copied = if source.is_null() || width == 0 || height == 0 || pitch < row_bytes {
            None
        } else {
            let mut pixels = Vec::with_capacity(row_bytes * height as usize);
            for row in 0..height as usize {
                // SAFETY: the surface has `height` rows of at least `pitch`
                // bytes each, and `row_bytes <= pitch`.
                pixels.extend_from_slice(std::slice::from_raw_parts(
                    source.add(row * pitch),
                    row_bytes,
                ));
            }
            Some(Surface {
                width,
                height,
                pixels,
            })
        };
        if locked {
            sdl3_sys::surface::SDL_UnlockSurface(raw);
        }
        copied
    }
}

/// Stand-in for `Surface.initFromPngIo` on the real sdl3 surface.
///
/// With `sdl-runtime` [`Sdl3SurfaceSource`] decodes PNGs for real; without it
/// callers inject an implementation (the no-link build cannot decode).
pub trait SurfaceSource {
    fn init_from_png_io(&mut self, data: &[u8]) -> Result<Surface, AtlasError>;
}

/// The default source: the adapter above.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sdl3SurfaceSource;

impl SurfaceSource for Sdl3SurfaceSource {
    fn init_from_png_io(&mut self, data: &[u8]) -> Result<Surface, AtlasError> {
        init_from_png_io(data)
    }
}

/// `@intCast` to `GLint`: Zig panics when the value does not fit, so mirror
/// that instead of Rust's truncating `as`.
fn gl_int(value: usize) -> GLint {
    GLint::try_from(value).expect("integer cast truncated bits")
}

/// `@intCast` to `GLsizei`.
fn gl_sizei(value: usize) -> GLsizei {
    GLsizei::try_from(value).expect("integer cast truncated bits")
}

pub fn load(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    data: &[u8],
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    load_wrapped(gl, surfaces, data, CLAMP_TO_EDGE, NEAREST, desaturate)
}

pub fn load_repeat(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    data: &[u8],
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    load_wrapped(gl, surfaces, data, REPEAT, NEAREST, desaturate)
}

pub fn load_blurred(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    data: &[u8],
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    load_wrapped(gl, surfaces, data, CLAMP_TO_EDGE, LINEAR, desaturate)
}

/// `loadMipmapped`. The Zig allocator parameter is gone: the scratch buffer is
/// a `Vec`, and a failed allocation aborts instead of returning
/// `error.OutOfMemory`.
pub fn load_mipmapped(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    data: &[u8],
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    let mut atlas = load_wrapped(gl, surfaces, data, CLAMP_TO_EDGE, NEAREST, desaturate)?;

    // `errdefer atlas.deinit()`: the texture is deleted if the mip build fails.
    match build_mips(gl, surfaces, &mut atlas, data, desaturate) {
        Ok(()) => Ok(atlas),
        Err(error) => {
            atlas.deinit(gl);
            Err(error)
        }
    }
}

fn build_mips(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    atlas: &mut Atlas,
    data: &[u8],
    desaturate: bool,
) -> Result<(), AtlasError> {
    // `defer surface.deinit()` / `defer converted.deinit()` become drops.
    let surface = surfaces.init_from_png_io(data)?;
    let mut converted = surface.convert_format(PixelFormat::RGBA32)?;
    let width = converted.get_width() as usize;
    let height = converted.get_height() as usize;
    let pixels = converted
        .get_pixels()
        .ok_or(AtlasError::SurfaceNotAccessible)?;
    anaglyph::pixels(desaturate, pixels);

    atlas.mip_levels = mip_levels_for(width, height);
    gl.tex_parameter_i(
        TEXTURE_2D,
        TEXTURE_MAX_LEVEL,
        GLint::from(atlas.mip_levels),
    );
    for level in 1..=atlas.mip_levels as usize {
        let w = gl_sizei(width >> level);
        let h = gl_sizei(height >> level);
        gl.tex_image_2d(
            TEXTURE_2D,
            gl_int(level),
            RGBA8 as GLint,
            w,
            h,
            0,
            RGBA,
            UNSIGNED_BYTE,
            None,
        );
    }
    let mut scratch = vec![0u8; mip_scratch_bytes(width, height)];
    upload_mips(gl, &mut scratch, pixels, width, height, 0, 0, atlas.mip_levels);
    Ok(())
}

pub fn mip_levels_for(width: usize, height: usize) -> u8 {
    if width != height || !width.is_power_of_two() || width < TILES_PER_ROW {
        return 0;
    }
    // `std.math.log2_int(usize, width / tiles_per_row)`.
    (width / TILES_PER_ROW).trailing_zeros() as u8
}

pub fn downsample(src: &[u8], width: usize, height: usize, dst: &mut [u8]) {
    let half_w = width / 2;
    let half_h = height / 2;
    for y in 0..half_h {
        for x in 0..half_w {
            let mut weighted = [0u32; 3];
            let mut plain = [0u32; 3];
            let mut alpha: u32 = 0;
            for d in [[0usize, 0], [1, 0], [0, 1], [1, 1]] {
                let at = ((y * 2 + d[1]) * width + x * 2 + d[0]) * 4;
                let a = u32::from(src[at + 3]);
                for c in 0..3 {
                    weighted[c] += u32::from(src[at + c]) * a;
                    plain[c] += u32::from(src[at + c]);
                }
                alpha += a;
            }
            let out = (y * half_w + x) * 4;
            for c in 0..3 {
                let value = if alpha == 0 {
                    (plain[c] + 2) / 4
                } else {
                    (weighted[c] + alpha / 2) / alpha
                };
                dst[out + c] = u8::try_from(value).expect("integer cast truncated bits");
            }
            dst[out + 3] =
                u8::try_from((alpha + 2) / 4).expect("integer cast truncated bits");
        }
    }
}

pub fn mip_scratch_bytes(width: usize, height: usize) -> usize {
    (width / 2) * (height / 2) * 4 * 2
}

pub fn upload_mips(
    gl: &mut dyn Gl,
    scratch: &mut [u8],
    pixels: &[u8],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    levels: u8,
) {
    if levels == 0 {
        return;
    }
    let half = (width / 2) * (height / 2) * 4;
    debug_assert!(scratch.len() >= half * 2);

    let mut w = width;
    let mut h = height;
    let mut level: u8 = 1;
    // The previous level's output; `None` means the original pixels.
    let mut current_len: Option<usize> = None;
    while level <= levels && w >= 2 && h >= 2 {
        let target_len = (w / 2) * (h / 2) * 4;
        let (first, second) = scratch.split_at_mut(half);
        // Levels alternate between the two halves, so the source of a level
        // always lives in the other half.
        let (target, source): (&mut [u8], &[u8]) = if level % 2 == 0 {
            (
                &mut first[..target_len],
                match current_len {
                    Some(len) => &second[..len],
                    None => pixels,
                },
            )
        } else {
            (
                &mut second[..target_len],
                match current_len {
                    Some(len) => &first[..len],
                    None => pixels,
                },
            )
        };
        downsample(source, w, h, target);
        w /= 2;
        h /= 2;
        gl.tex_sub_image_2d(
            TEXTURE_2D,
            GLint::from(level),
            gl_int(x >> level),
            gl_int(y >> level),
            gl_sizei(w),
            gl_sizei(h),
            RGBA,
            UNSIGNED_BYTE,
            target,
        );
        current_len = Some(target_len);
        level += 1;
    }
}

static ANISOTROPY_LIMIT: OnceLock<f32> = OnceLock::new();

fn max_anisotropy(gl: &mut dyn Gl) -> f32 {
    if let Some(limit) = ANISOTROPY_LIMIT.get() {
        return *limit;
    }
    let mut supported = false;
    let mut count: GLint = 0;
    gl.get_integerv(NUM_EXTENSIONS, std::slice::from_mut(&mut count));
    for index in 0..count.max(0) as usize {
        let Some(name) = gl.get_string_i(EXTENSIONS, index as GLuint) else {
            continue;
        };
        if name.ends_with("texture_filter_anisotropic") {
            supported = true;
        }
    }
    let mut limit: f32 = 1.0;
    if supported {
        gl.get_floatv(
            MAX_TEXTURE_MAX_ANISOTROPY_EXT,
            std::slice::from_mut(&mut limit),
        );
    }
    *ANISOTROPY_LIMIT.get_or_init(|| limit.max(1.0))
}

impl Atlas {
    pub fn apply_filtering(&self, gl: &mut dyn Gl, filtering: Filtering) {
        if self.mip_levels == 0 {
            return;
        }
        self.bind(gl);
        let mipmaps = filtering.mipmaps;
        gl.tex_parameter_i(
            TEXTURE_2D,
            TEXTURE_MIN_FILTER,
            if mipmaps {
                NEAREST_MIPMAP_LINEAR
            } else {
                NEAREST
            } as GLint,
        );
        let limit = max_anisotropy(gl);
        if limit > 1.0 {
            gl.tex_parameter_f(
                TEXTURE_2D,
                TEXTURE_MAX_ANISOTROPY_EXT,
                if mipmaps {
                    filtering.anisotropy.min(limit)
                } else {
                    1.0
                },
            );
        }
    }
}

pub fn unused_tiles(pixels: &[u8], width: usize, height: usize) -> TileSet {
    let mut free = TileSet::EMPTY;
    if width != TILES_PER_ROW * TILE_PIXELS || height != TILES_PER_ROW * TILE_PIXELS {
        return free;
    }

    for index in 0..TILE_COUNT {
        let left = (index % TILES_PER_ROW) * TILE_PIXELS;
        let top = (index / TILES_PER_ROW) * TILE_PIXELS;

        let mut opaque_pixel = false;
        'rows: for row in 0..TILE_PIXELS {
            let start = ((top + row) * width + left) * 4;
            for column in 0..TILE_PIXELS {
                if pixels[start + column * 4 + 3] != 0 {
                    opaque_pixel = true;
                    break 'rows;
                }
            }
        }
        if !opaque_pixel {
            free.set(index);
        }
    }
    free
}

impl Atlas {
    pub fn claim_tile(&mut self) -> Option<u8> {
        let index = self.free_tiles.find_first_set()?;
        self.free_tiles.unset(index);
        Some(index as u8)
    }

    pub fn release_tile(&mut self, index: u8) {
        self.free_tiles.set(index as usize);
    }

    pub fn free_tile_count(&self) -> usize {
        self.free_tiles.count()
    }
}

fn load_wrapped(
    gl: &mut dyn Gl,
    surfaces: &mut dyn SurfaceSource,
    data: &[u8],
    wrap: GLenum,
    filter: GLenum,
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    // `defer surface.deinit()` / `defer converted.deinit()` become drops.
    let surface = surfaces.init_from_png_io(data)?;
    let mut converted = surface.convert_format(PixelFormat::RGBA32)?;

    let width = GLsizei::try_from(converted.get_width()).expect("integer cast truncated bits");
    let height = GLsizei::try_from(converted.get_height()).expect("integer cast truncated bits");
    let pixels = converted
        .get_pixels()
        .ok_or(AtlasError::SurfaceNotAccessible)?;
    anaglyph::pixels(desaturate, pixels);

    let mut texture: GLuint = 0;
    gl.gen_textures(std::slice::from_mut(&mut texture));
    gl.bind_texture(TEXTURE_2D, texture);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MIN_FILTER, filter as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MAG_FILTER, filter as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_S, wrap as GLint);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_T, wrap as GLint);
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

    Ok(Atlas {
        texture,
        free_tiles: unused_tiles(pixels, width as usize, height as usize),
        mip_levels: 0,
    })
}

impl Atlas {
    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(TEXTURE_2D, self.texture);
    }

    pub fn deinit(self, gl: &mut dyn Gl) {
        gl.delete_textures(&[self.texture]);
    }
}

pub fn tile_uv(index: u8) -> Uv {
    let tile_size: f32 = 1.0 / TILES_PER_ROW as f32;
    let col = (index as usize % TILES_PER_ROW) as f32;
    let row = (index as usize / TILES_PER_ROW) as f32;
    Uv {
        u0: col * tile_size,
        v0: row * tile_size,
        u1: (col + 1.0) * tile_size,
        v1: (row + 1.0) * tile_size,
    }
}

#[cfg(test)]
fn blank_atlas_pixels(buffer: &mut [u8]) {
    buffer.fill(0);
}

#[cfg(test)]
fn paint_tile(buffer: &mut [u8], index: usize) {
    let width = TILES_PER_ROW * TILE_PIXELS;
    let left = (index % TILES_PER_ROW) * TILE_PIXELS;
    let top = (index / TILES_PER_ROW) * TILE_PIXELS;
    for row in 0..TILE_PIXELS {
        let start = ((top + row) * width + left) * 4;
        for column in 0..TILE_PIXELS {
            buffer[start + column * 4 + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gl::constants::{
        TEXTURE_2D, TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER, TEXTURE_WRAP_S, TEXTURE_WRAP_T,
    };
    use rosebed_gl::{GLenum, GLfloat, GLint, GLsizei, GLuint, Gl, NullGl};

    // The ported test expressions keep the atlas's original alias spelling.
    type GlUint = GLuint;
    type GlInt = GLint;
    type GlSizei = GLsizei;
    type GlEnum = GLenum;
    // `texParameteri` takes the tokens as GLint, so the recorded parameters are
    // compared in that type.
    const NEAREST: GLint = rosebed_gl::constants::NEAREST as GLint;
    const CLAMP_TO_EDGE: GLint = rosebed_gl::constants::CLAMP_TO_EDGE as GLint;

    /// Records the GL calls the atlas makes and delegates everything else to
    /// [`NullGl`]. The anisotropy queries are not exercised by these tests, so
    /// they are unreachable: `ANISOTROPY_LIMIT` is process-wide and a test must
    /// not poison it for the others.
    #[derive(Default)]
    struct MockGl {
        null: NullGl,
        next_texture: GlUint,
        bound: Vec<GlUint>,
        int_params: Vec<(GlEnum, GlEnum, GlInt)>,
        images: Vec<(GlInt, GlSizei, GlSizei, Option<Vec<u8>>)>,
        sub_images: Vec<(GlInt, GlSizei, GlSizei, Vec<u8>)>,
        deleted: Vec<GlUint>,
    }

    impl MockGl {
        fn new() -> MockGl {
            MockGl {
                next_texture: 1,
                ..MockGl::default()
            }
        }
    }

    impl Gl for MockGl {
        // --- the calls the atlas makes, recorded ---------------------------
        fn gen_textures(&mut self, textures: &mut [GlUint]) {
            for texture in textures {
                *texture = self.next_texture;
                self.next_texture += 1;
            }
        }

        fn delete_textures(&mut self, textures: &[GlUint]) {
            self.deleted.extend_from_slice(textures);
        }

        fn bind_texture(&mut self, target: GlEnum, texture: GlUint) {
            self.null.bind_texture(target, texture);
            self.bound.push(texture);
        }

        fn tex_parameter_i(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
            self.int_params.push((target, pname, param));
        }

        fn tex_parameter_f(&mut self, _target: GlEnum, _pname: GlEnum, _param: GLfloat) {
            unreachable!("apply_filtering is not exercised here")
        }

        fn tex_image_2d(
            &mut self,
            _target: GlEnum,
            level: GlInt,
            _internal_format: GlInt,
            width: GlSizei,
            height: GlSizei,
            _border: GlInt,
            _format: GlEnum,
            _ty: GlEnum,
            pixels: Option<&[u8]>,
        ) {
            self.images
                .push((level, width, height, pixels.map(<[u8]>::to_vec)));
        }

        fn tex_sub_image_2d(
            &mut self,
            _target: GlEnum,
            level: GlInt,
            _x_offset: GlInt,
            _y_offset: GlInt,
            width: GlSizei,
            height: GlSizei,
            _format: GlEnum,
            _ty: GlEnum,
            pixels: &[u8],
        ) {
            self.sub_images
                .push((level, width, height, pixels.to_vec()));
        }

        fn get_integerv(&mut self, _pname: GlEnum, _data: &mut [GlInt]) {
            unreachable!("anisotropy is not queried here")
        }

        fn get_floatv(&mut self, _pname: GlEnum, _data: &mut [GLfloat]) {
            unreachable!("anisotropy is not queried here")
        }

        fn get_string_i(&mut self, _name: GlEnum, _index: GlUint) -> Option<String> {
            unreachable!("anisotropy is not queried here")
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
        fn line_width(&mut self, width: GLfloat) { self.null.line_width(width) }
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
        fn clear(&mut self, mask: rosebed_gl::GLbitfield) { self.null.clear(mask) }
        fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
            self.null.pixel_store_i(pname, param)
        }
        fn active_texture(&mut self, texture: GLenum) { self.null.active_texture(texture) }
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
        fn gen_buffers(&mut self, buffers: &mut [GlUint]) { self.null.gen_buffers(buffers) }
        fn delete_buffers(&mut self, buffers: &[GlUint]) { self.null.delete_buffers(buffers) }
        fn bind_buffer(&mut self, target: GLenum, buffer: GlUint) {
            self.null.bind_buffer(target, buffer)
        }
        fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
            self.null.buffer_data(target, data, usage)
        }
        fn gen_vertex_arrays(&mut self, arrays: &mut [GlUint]) {
            self.null.gen_vertex_arrays(arrays)
        }
        fn delete_vertex_arrays(&mut self, arrays: &[GlUint]) {
            self.null.delete_vertex_arrays(arrays)
        }
        fn bind_vertex_array(&mut self, array: GlUint) {
            self.null.bind_vertex_array(array)
        }
        fn enable_vertex_attrib_array(&mut self, index: GlUint) {
            self.null.enable_vertex_attrib_array(index)
        }
        fn vertex_attrib_pointer(
            &mut self,
            index: GlUint,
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
        fn gen_queries(&mut self, ids: &mut [GlUint]) { self.null.gen_queries(ids) }
        fn delete_queries(&mut self, ids: &[GlUint]) { self.null.delete_queries(ids) }
        fn begin_query(&mut self, target: GLenum, id: GlUint) {
            self.null.begin_query(target, id)
        }
        fn end_query(&mut self, target: GLenum) { self.null.end_query(target) }
        fn get_query_object_uiv(&mut self, id: GlUint, pname: GLenum, params: &mut GlUint) {
            self.null.get_query_object_uiv(id, pname, params)
        }
        fn create_shader(&mut self, kind: GLenum) -> GlUint { self.null.create_shader(kind) }
        fn shader_source(&mut self, shader: GlUint, source: &str) {
            self.null.shader_source(shader, source)
        }
        fn compile_shader(&mut self, shader: GlUint) { self.null.compile_shader(shader) }
        fn get_shader_iv(&mut self, shader: GlUint, pname: GLenum, params: &mut GlInt) {
            self.null.get_shader_iv(shader, pname, params)
        }
        fn get_shader_info_log(&mut self, shader: GlUint, log: &mut [u8]) -> GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: GlUint) { self.null.delete_shader(shader) }
        fn create_program(&mut self) -> GlUint { self.null.create_program() }
        fn attach_shader(&mut self, program: GlUint, shader: GlUint) {
            self.null.attach_shader(program, shader)
        }
        fn link_program(&mut self, program: GlUint) { self.null.link_program(program) }
        fn get_program_iv(&mut self, program: GlUint, pname: GLenum, params: &mut GlInt) {
            self.null.get_program_iv(program, pname, params)
        }
        fn get_program_info_log(&mut self, program: GlUint, log: &mut [u8]) -> GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(&mut self, program: GlUint, name: &str) -> GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: GlUint) { self.null.use_program(program) }
        fn delete_program(&mut self, program: GlUint) { self.null.delete_program(program) }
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
            transpose: rosebed_gl::GLboolean,
            value: &[GLfloat],
        ) {
            self.null.uniform_matrix_4fv(location, count, transpose, value)
        }
    }

    /// Hands out one pre-decoded surface in place of PNG decoding.
    struct MemorySource {
        surface: Option<Surface>,
    }

    impl SurfaceSource for MemorySource {
        fn init_from_png_io(&mut self, _data: &[u8]) -> Result<Surface, AtlasError> {
            self.surface.take().ok_or(AtlasError::PngDecodeUnavailable)
        }
    }

    #[test]
    fn a_tile_with_no_opaque_pixel_anywhere_counts_as_free() {
        let side = TILES_PER_ROW * TILE_PIXELS;
        let mut pixels = vec![0u8; side * side * 4];
        blank_atlas_pixels(&mut pixels);

        paint_tile(&mut pixels, 0);
        paint_tile(&mut pixels, 17);
        paint_tile(&mut pixels, TILE_COUNT - 1);

        let free = unused_tiles(&pixels, side, side);
        assert_eq!(TILE_COUNT - 3, free.count());
        assert!(!free.is_set(0));
        assert!(!free.is_set(17));
        assert!(!free.is_set(TILE_COUNT - 1));
        assert!(free.is_set(1));
    }

    #[test]
    fn claiming_hands_out_each_free_tile_once_and_releasing_gives_it_back() {
        let side = TILES_PER_ROW * TILE_PIXELS;
        let mut pixels = vec![0u8; side * side * 4];
        blank_atlas_pixels(&mut pixels);
        for index in 0..TILE_COUNT - 2 {
            paint_tile(&mut pixels, index);
        }

        let mut atlas = Atlas {
            texture: 0,
            free_tiles: unused_tiles(&pixels, side, side),
            mip_levels: 0,
        };
        assert_eq!(2, atlas.free_tile_count());

        let first = atlas.claim_tile().unwrap();
        let second = atlas.claim_tile().unwrap();
        assert_ne!(first, second);
        assert!(atlas.claim_tile().is_none());

        atlas.release_tile(first);
        assert_eq!(first, atlas.claim_tile().unwrap());
    }

    #[test]
    fn a_mip_level_averages_colour_by_coverage_so_cut_out_edges_never_darken() {
        let src = [
            200u8, 100, 50, 255, 0, 0, 0, 0, 200, 100, 50, 255, 0, 0, 0, 0,
        ];
        let mut dst = [0u8; 4];
        downsample(&src, 2, 2, &mut dst);
        assert_eq!([200, 100, 50, 128], dst);
    }

    #[test]
    fn the_atlas_stops_shrinking_once_a_tile_is_a_single_pixel() {
        assert_eq!(4, mip_levels_for(256, 256));
        assert_eq!(5, mip_levels_for(512, 512));
        assert_eq!(0, mip_levels_for(256, 128));
        assert_eq!(0, mip_levels_for(300, 300));
    }

    #[test]
    fn tile_uv_maps_a_tile_index_onto_the_grid() {
        assert_eq!(
            tile_uv(17),
            Uv {
                u0: 1.0 / 16.0,
                v0: 1.0 / 16.0,
                u1: 2.0 / 16.0,
                v1: 2.0 / 16.0,
            }
        );
        assert_eq!(
            tile_uv(255),
            Uv {
                u0: 15.0 / 16.0,
                v0: 15.0 / 16.0,
                u1: 1.0,
                v1: 1.0,
            }
        );
    }

    #[test]
    fn upload_mips_downsamples_each_level_before_uploading_it() {
        // Each 2x2 quadrant of the 4x4 source is one solid opaque colour.
        let quadrant = |x: usize, y: usize| -> [u8; 4] {
            match (x / 2, y / 2) {
                (0, 0) => [100, 0, 0, 255],
                (1, 0) => [0, 100, 0, 255],
                (0, 1) => [0, 0, 100, 255],
                _ => [200, 200, 200, 255],
            }
        };
        let mut source = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                source.extend_from_slice(&quadrant(x, y));
            }
        }

        let mut gl = MockGl::new();
        let mut scratch = vec![0u8; mip_scratch_bytes(4, 4)];
        upload_mips(&mut gl, &mut scratch, &source, 4, 4, 0, 0, 2);

        assert_eq!(
            gl.sub_images,
            vec![
                (
                    1,
                    2,
                    2,
                    vec![
                        100, 0, 0, 255, 0, 100, 0, 255, 0, 0, 100, 255, 200, 200, 200, 255
                    ]
                ),
                (2, 1, 1, vec![75, 75, 75, 255]),
            ]
        );
    }

    #[test]
    fn load_uploads_the_converted_surface_and_marks_free_tiles() {
        let side = TILES_PER_ROW * TILE_PIXELS;
        let pixels = vec![0u8; side * side * 4];
        let mut surfaces = MemorySource {
            surface: Some(Surface::from_rgba32(
                side as u32,
                side as u32,
                pixels.clone(),
            )),
        };
        let mut gl = MockGl::new();

        let atlas = load(&mut gl, &mut surfaces, b"png", false).unwrap();

        assert_eq!(atlas.texture, 1);
        assert_eq!(atlas.mip_levels, 0);
        assert_eq!(atlas.free_tile_count(), TILE_COUNT);
        assert_eq!(gl.bound, vec![1]);
        assert_eq!(
            gl.int_params,
            vec![
                (TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST),
                (TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST),
                (TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ]
        );
        assert_eq!(
            gl.images,
            vec![(0, side as GlSizei, side as GlSizei, Some(pixels))]
        );
    }
}
