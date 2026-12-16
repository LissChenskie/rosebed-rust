//! Port of `src/render/Atlas.zig`.
//!
//! One texture holds a 16x16 grid of 16x16 tiles. The atlas remembers which
//! tiles were entirely transparent when it was loaded and hands them out with
//! [`Atlas::claim_tile`], and it can build a mip chain that averages colour by
//! coverage so cut-out edges never darken.
//!
//! The original talks to the generated `gl` OpenGL bindings and to `sdl3` for
//! PNG decoding. Both are external dependencies that are not ported yet, so
//! each is replaced by the smallest local shim for exactly what this file
//! uses, marked `PORT-STUB:`: the GL entry points sit behind the [`Gl`]
//! trait and PNG loading behind [`SurfaceSource`].

use std::sync::OnceLock;

pub const TILES_PER_ROW: usize = 16;
pub const TILE_PIXELS: usize = 16;
pub const TILE_COUNT: usize = TILES_PER_ROW * TILES_PER_ROW;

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
/// `gl.TEXTURE_MAG_FILTER`.
pub const TEXTURE_MAG_FILTER: GlEnum = 0x2800;
/// `gl.TEXTURE_MIN_FILTER`.
pub const TEXTURE_MIN_FILTER: GlEnum = 0x2801;
/// `gl.TEXTURE_WRAP_S`.
pub const TEXTURE_WRAP_S: GlEnum = 0x2802;
/// `gl.TEXTURE_WRAP_T`.
pub const TEXTURE_WRAP_T: GlEnum = 0x2803;
/// `gl.NEAREST`.
pub const NEAREST: GlInt = 0x2600;
/// `gl.LINEAR`.
pub const LINEAR: GlInt = 0x2601;
/// `gl.NEAREST_MIPMAP_LINEAR`.
pub const NEAREST_MIPMAP_LINEAR: GlInt = 0x2702;
/// `gl.REPEAT`.
pub const REPEAT: GlInt = 0x2901;
/// `gl.CLAMP_TO_EDGE`.
pub const CLAMP_TO_EDGE: GlInt = 0x812F;
/// `gl.RGBA8`.
pub const RGBA8: GlInt = 0x8058;
/// `gl.RGBA`.
pub const RGBA: GlEnum = 0x1908;
/// `gl.UNSIGNED_BYTE`.
pub const UNSIGNED_BYTE: GlEnum = 0x1401;
/// `gl.TEXTURE_MAX_LEVEL`.
pub const TEXTURE_MAX_LEVEL: GlEnum = 0x813D;
/// `gl.NUM_EXTENSIONS`.
pub const NUM_EXTENSIONS: GlEnum = 0x821D;
/// `gl.EXTENSIONS`.
pub const EXTENSIONS: GlEnum = 0x1F03;

/// `texture_max_anisotropy` from `Atlas.zig`
/// (`GL_TEXTURE_MAX_ANISOTROPY`).
pub const TEXTURE_MAX_ANISOTROPY: GlEnum = 0x84FE;
/// `max_texture_max_anisotropy` from `Atlas.zig`
/// (`GL_MAX_TEXTURE_MAX_ANISOTROPY`).
pub const MAX_TEXTURE_MAX_ANISOTROPY: GlEnum = 0x84FF;

// PORT-STUB: the `gl` OpenGL bindings are external and not ported. This trait
// extracts exactly the GL entry points `Atlas.zig` calls, with the same names
// in snake_case. A real implementation arrives with the Rust gl crate.
pub trait Gl {
    /// `glGenTextures`.
    fn gen_textures(&mut self, textures: &mut [GlUint]);
    /// `glDeleteTextures`.
    fn delete_textures(&mut self, textures: &[GlUint]);
    /// `glBindTexture`.
    fn bind_texture(&mut self, target: GlEnum, texture: GlUint);
    /// `glTexParameteri`.
    fn tex_parameter_i(&mut self, target: GlEnum, pname: GlEnum, param: GlInt);
    /// `glTexParameterf`.
    fn tex_parameter_f(&mut self, target: GlEnum, pname: GlEnum, param: f32);
    /// `glTexImage2D`. A `None` pixel pointer is the original's `null`.
    fn tex_image_2d(
        &mut self,
        target: GlEnum,
        level: GlInt,
        internal_format: GlInt,
        width: GlSizei,
        height: GlSizei,
        border: GlInt,
        format: GlEnum,
        ty: GlEnum,
        pixels: Option<&[u8]>,
    );
    /// `glTexSubImage2D`.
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
    /// `glGetIntegerv`.
    fn get_integer_v(&mut self, pname: GlEnum, params: &mut GlInt);
    /// `glGetFloatv`.
    fn get_float_v(&mut self, pname: GlEnum, params: &mut f32);
    /// `glGetStringi`. The real binding returns a NUL-terminated C string.
    fn get_string_i(&mut self, name: GlEnum, index: GlUint) -> Option<String>;
}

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
    pub texture: GlUint,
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
    /// PORT-STUB: the sdl3 PNG decoder is not ported yet.
    PngDecodeUnavailable,
}

impl std::fmt::Display for AtlasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AtlasError::SurfaceNotAccessible => f.write_str("surface not accessible"),
            AtlasError::PngDecodeUnavailable => f.write_str("png decoding is not ported yet"),
        }
    }
}

impl std::error::Error for AtlasError {}

// PORT-STUB: minimal `sdl3.surface` shim, extracted from the `sdl3`
// bindings. `Atlas.zig` reads a PNG from memory, converts it to
// ARRAY_RGBA32 and queries width/height/pixels. The real binding is an
// external dependency that must become a Rust crate later.
pub mod sdl3 {
    pub mod surface {
        use super::super::AtlasError;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum PixelFormat {
            /// `SDL_PIXELFORMAT_ARRAY_RGBA32`.
            ArrayRgba32,
        }

        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Surface {
            width: u32,
            height: u32,
            pixels: Vec<u8>,
        }

        impl Surface {
            /// `Surface.initFromPngIo(try .initFromConstMem(data), true)`.
            ///
            /// PORT-STUB: PNG decoding lives in the external sdl3 binding, so
            /// this reports [`AtlasError::PngDecodeUnavailable`] until it is
            /// ported. [`Surface::from_rgba32`] feeds already-decoded pixels
            /// through the rest of the pipeline for now.
            pub fn init_from_png_io(data: &[u8]) -> Result<Surface, AtlasError> {
                let _ = data;
                Err(AtlasError::PngDecodeUnavailable)
            }

            /// An already-converted ARRAY_RGBA32 surface: the shape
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
            pub fn convert_format(
                &self,
                format: PixelFormat,
            ) -> Result<Surface, AtlasError> {
                match format {
                    PixelFormat::ArrayRgba32 => Ok(self.clone()),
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

            /// `Surface.getPixels`. The binding hands back a mutable slice
            /// because callers such as the anaglyph tint rewrite it in place.
            pub fn get_pixels(&mut self) -> Option<&mut [u8]> {
                Some(&mut self.pixels)
            }

            /// `Surface.deinit`: the pixels are owned and freed on drop.
            pub fn deinit(self) {}
        }
    }
}

// PORT-STUB: stand-in for `sdl3.surface.Surface.initFromPngIo`. The real
// binding decodes PNG bytes; until it is ported, callers inject an
// implementation.
pub trait SurfaceSource {
    fn init_from_png_io(&mut self, data: &[u8]) -> Result<sdl3::surface::Surface, AtlasError>;
}

/// The default source: the sdl3 shim above, which cannot decode PNG yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sdl3SurfaceSource;

impl SurfaceSource for Sdl3SurfaceSource {
    fn init_from_png_io(&mut self, data: &[u8]) -> Result<sdl3::surface::Surface, AtlasError> {
        sdl3::surface::Surface::init_from_png_io(data)
    }
}

// PORT-STUB: minimal stand-in for `src/render/anaglyph.zig`. `Atlas.zig` only
// uses `pixels`, which tints every RGBA pixel in place; the rest of anaglyph
// (projection/view shifts, colour masks) is not needed here.
pub mod anaglyph {
    pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
        if !enabled {
            return rgb;
        }
        let [r, g, b] = rgb.map(u32::from);
        [
            ((r * 30 + g * 59 + b * 11) / 100) as u8,
            ((r * 30 + g * 70) / 100) as u8,
            ((r * 30 + b * 70) / 100) as u8,
        ]
    }

    pub fn pixels(enabled: bool, rgba: &mut [u8]) {
        if !enabled {
            return;
        }
        let mut offset: usize = 0;
        while offset + 4 <= rgba.len() {
            let tinted = tint(true, [rgba[offset], rgba[offset + 1], rgba[offset + 2]]);
            rgba[offset..offset + 3].copy_from_slice(&tinted);
            offset += 4;
        }
    }
}

/// `@intCast` to `GlInt`: Zig panics when the value does not fit, so mirror
/// that instead of Rust's truncating `as`.
fn gl_int(value: usize) -> GlInt {
    GlInt::try_from(value).expect("integer cast truncated bits")
}

/// `@intCast` to `GlSizei`.
fn gl_sizei(value: usize) -> GlSizei {
    GlSizei::try_from(value).expect("integer cast truncated bits")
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
    let mut converted = surface.convert_format(sdl3::surface::PixelFormat::ArrayRgba32)?;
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
        GlInt::from(atlas.mip_levels),
    );
    for level in 1..=atlas.mip_levels as usize {
        let w = gl_sizei(width >> level);
        let h = gl_sizei(height >> level);
        gl.tex_image_2d(
            TEXTURE_2D,
            gl_int(level),
            RGBA8,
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
            GlInt::from(level),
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
    let mut count: GlInt = 0;
    gl.get_integer_v(NUM_EXTENSIONS, &mut count);
    for index in 0..count.max(0) as usize {
        let Some(name) = gl.get_string_i(EXTENSIONS, index as GlUint) else {
            continue;
        };
        if name.ends_with("texture_filter_anisotropic") {
            supported = true;
        }
    }
    let mut limit: f32 = 1.0;
    if supported {
        gl.get_float_v(MAX_TEXTURE_MAX_ANISOTROPY, &mut limit);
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
            if mipmaps { NEAREST_MIPMAP_LINEAR } else { NEAREST },
        );
        let limit = max_anisotropy(gl);
        if limit > 1.0 {
            gl.tex_parameter_f(
                TEXTURE_2D,
                TEXTURE_MAX_ANISOTROPY,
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
    wrap: GlInt,
    filter: GlInt,
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    // `defer surface.deinit()` / `defer converted.deinit()` become drops.
    let surface = surfaces.init_from_png_io(data)?;
    let mut converted = surface.convert_format(sdl3::surface::PixelFormat::ArrayRgba32)?;

    let width = GlSizei::try_from(converted.get_width()).expect("integer cast truncated bits");
    let height = GlSizei::try_from(converted.get_height()).expect("integer cast truncated bits");
    let pixels = converted
        .get_pixels()
        .ok_or(AtlasError::SurfaceNotAccessible)?;
    anaglyph::pixels(desaturate, pixels);

    let mut texture: GlUint = 0;
    gl.gen_textures(std::slice::from_mut(&mut texture));
    gl.bind_texture(TEXTURE_2D, texture);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MIN_FILTER, filter);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_MAG_FILTER, filter);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_S, wrap);
    gl.tex_parameter_i(TEXTURE_2D, TEXTURE_WRAP_T, wrap);
    gl.tex_image_2d(
        TEXTURE_2D,
        0,
        RGBA8,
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

    /// Records the GL calls the atlas makes. The anisotropy queries are not
    /// exercised by these tests, so they are unreachable: `ANISOTROPY_LIMIT`
    /// is process-wide and a test must not poison it for the others.
    #[derive(Default)]
    struct MockGl {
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
        fn gen_textures(&mut self, textures: &mut [GlUint]) {
            for texture in textures {
                *texture = self.next_texture;
                self.next_texture += 1;
            }
        }

        fn delete_textures(&mut self, textures: &[GlUint]) {
            self.deleted.extend_from_slice(textures);
        }

        fn bind_texture(&mut self, _target: GlEnum, texture: GlUint) {
            self.bound.push(texture);
        }

        fn tex_parameter_i(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
            self.int_params.push((target, pname, param));
        }

        fn tex_parameter_f(&mut self, _target: GlEnum, _pname: GlEnum, _param: f32) {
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
            _xoffset: GlInt,
            _yoffset: GlInt,
            width: GlSizei,
            height: GlSizei,
            _format: GlEnum,
            _ty: GlEnum,
            pixels: &[u8],
        ) {
            self.sub_images
                .push((level, width, height, pixels.to_vec()));
        }

        fn get_integer_v(&mut self, _pname: GlEnum, _params: &mut GlInt) {
            unreachable!("anisotropy is not queried here")
        }

        fn get_float_v(&mut self, _pname: GlEnum, _params: &mut f32) {
            unreachable!("anisotropy is not queried here")
        }

        fn get_string_i(&mut self, _name: GlEnum, _index: GlUint) -> Option<String> {
            unreachable!("anisotropy is not queried here")
        }
    }

    /// Hands out one pre-decoded surface in place of PNG decoding.
    struct MemorySource {
        surface: Option<sdl3::surface::Surface>,
    }

    impl SurfaceSource for MemorySource {
        fn init_from_png_io(
            &mut self,
            _data: &[u8],
        ) -> Result<sdl3::surface::Surface, AtlasError> {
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
            surface: Some(sdl3::surface::Surface::from_rgba32(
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
