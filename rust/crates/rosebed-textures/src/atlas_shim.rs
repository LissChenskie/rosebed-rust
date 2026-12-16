//! PORT-STUB: stands in for `src/render/Atlas.zig`, of which only the pieces
//! `Textures.zig` and `TextureFx.zig` use are covered here: the four load
//! constructors, `tiles_per_row`, `mip_levels`, `bind`, `deinit`,
//! `mipScratchBytes` and `uploadMips` (plus the `downsample` it calls).
//!
//! GL calls go through the no-op [`crate::gl_shim`] and PNG decoding through
//! the [`crate::sdl3_shim`], so loading real PNG bytes reports an error until
//! those bindings are ported. The pure pixel math (`downsample`,
//! `mip_levels_for`, `mip_scratch_bytes`, `upload_mips`) is carried over
//! exactly. The free-tile bookkeeping of the full Atlas is not needed by the
//! files in this crate and is left out.

use crate::anaglyph_shim;
use crate::gl_shim as gl;
use crate::sdl3_shim::surface::{PixelFormat, Surface, SurfaceError};

pub const TILES_PER_ROW: usize = 16;
pub const TILE_PIXELS: usize = 16;
pub const TILE_COUNT: usize = TILES_PER_ROW * TILE_PIXELS;

/// `Atlas`: a GL texture handle plus its mip level count. `Copy` matches the
/// Zig struct's value semantics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    pub texture: gl::Uint,
    pub mip_levels: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasError {
    Surface(SurfaceError),
    SurfaceNotAccessible,
}

impl From<SurfaceError> for AtlasError {
    fn from(err: SurfaceError) -> Self {
        AtlasError::Surface(err)
    }
}

impl std::fmt::Display for AtlasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AtlasError::Surface(err) => err.fmt(f),
            AtlasError::SurfaceNotAccessible => f.write_str("surface not accessible"),
        }
    }
}

impl std::error::Error for AtlasError {}

impl Atlas {
    /// `Atlas.load`.
    pub fn load(data: &[u8], desaturate: bool) -> Result<Atlas, AtlasError> {
        Self::load_wrapped(data, gl::CLAMP_TO_EDGE, gl::NEAREST, desaturate)
    }

    /// `Atlas.loadRepeat`.
    pub fn load_repeat(data: &[u8], desaturate: bool) -> Result<Atlas, AtlasError> {
        Self::load_wrapped(data, gl::REPEAT, gl::NEAREST, desaturate)
    }

    /// `Atlas.loadBlurred`.
    pub fn load_blurred(data: &[u8], desaturate: bool) -> Result<Atlas, AtlasError> {
        Self::load_wrapped(data, gl::CLAMP_TO_EDGE, gl::LINEAR, desaturate)
    }

    /// `Atlas.loadMipmapped`.
    pub fn load_mipmapped(data: &[u8], desaturate: bool) -> Result<Atlas, AtlasError> {
        let mut atlas = Self::load_wrapped(data, gl::CLAMP_TO_EDGE, gl::NEAREST, desaturate)?;

        let surface = Surface::init_from_png_io(data, true)?;
        let converted = surface.convert_format(PixelFormat::ArrayRgba32)?;
        let width = converted.get_width() as usize;
        let height = converted.get_height() as usize;
        let mut pixels = converted
            .get_pixels()
            .ok_or(AtlasError::SurfaceNotAccessible)?
            .to_vec();
        anaglyph_shim::pixels(desaturate, &mut pixels);

        atlas.mip_levels = mip_levels_for(width, height);
        gl::TexParameteri(
            gl::TEXTURE_2D,
            gl::TEXTURE_MAX_LEVEL,
            atlas.mip_levels as gl::Int,
        );
        for level in 1..=atlas.mip_levels as usize {
            let w = (width >> level) as gl::Sizei;
            let h = (height >> level) as gl::Sizei;
            gl::TexImage2D(
                gl::TEXTURE_2D,
                level as gl::Int,
                gl::RGBA8 as gl::Int,
                w,
                h,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                None,
            );
        }
        let mut scratch = vec![0u8; mip_scratch_bytes(width, height)];
        upload_mips(&mut scratch, &pixels, width, height, 0, 0, atlas.mip_levels);
        Ok(atlas)
    }

    fn load_wrapped(
        data: &[u8],
        wrap: gl::Enum,
        filter: gl::Enum,
        desaturate: bool,
    ) -> Result<Atlas, AtlasError> {
        let surface = Surface::init_from_png_io(data, true)?;
        let converted = surface.convert_format(PixelFormat::ArrayRgba32)?;

        let width = converted.get_width() as gl::Sizei;
        let height = converted.get_height() as gl::Sizei;
        let mut pixels = converted
            .get_pixels()
            .ok_or(AtlasError::SurfaceNotAccessible)?
            .to_vec();
        anaglyph_shim::pixels(desaturate, &mut pixels);

        let mut texture: gl::Uint = 0;
        gl::GenTextures(1, Some(std::slice::from_mut(&mut texture)));
        gl::BindTexture(gl::TEXTURE_2D, texture);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, filter as gl::Int);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, filter as gl::Int);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, wrap as gl::Int);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, wrap as gl::Int);
        gl::TexImage2D(
            gl::TEXTURE_2D,
            0,
            gl::RGBA8 as gl::Int,
            width,
            height,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            Some(&pixels),
        );

        Ok(Atlas {
            texture,
            mip_levels: 0,
        })
    }

    /// `Atlas.bind`.
    pub fn bind(&self) {
        gl::BindTexture(gl::TEXTURE_2D, self.texture);
    }

    /// `Atlas.deinit`: deletes the GL texture.
    pub fn deinit(self) {
        gl::DeleteTextures(1, &[self.texture]);
    }
}

/// `Atlas.mipLevelsFor`.
pub fn mip_levels_for(width: usize, height: usize) -> u8 {
    if width != height || !width.is_power_of_two() || width < TILES_PER_ROW {
        return 0;
    }
    (width / TILES_PER_ROW).ilog2() as u8
}

/// `Atlas.downsample`: averages colour by coverage so cut-out edges never
/// darken.
pub fn downsample(src: &[u8], width: usize, height: usize, dst: &mut [u8]) {
    let half_w = width / 2;
    let half_h = height / 2;
    for y in 0..half_h {
        for x in 0..half_w {
            let mut weighted: [u32; 3] = [0, 0, 0];
            let mut plain: [u32; 3] = [0, 0, 0];
            let mut alpha: u32 = 0;
            for d in [[0usize, 0], [1, 0], [0, 1], [1, 1]] {
                let at = ((y * 2 + d[1]) * width + x * 2 + d[0]) * 4;
                let a: u32 = src[at + 3] as u32;
                for c in 0..3 {
                    weighted[c] += src[at + c] as u32 * a;
                    plain[c] += src[at + c] as u32;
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
                dst[out + c] = value as u8;
            }
            dst[out + 3] = ((alpha + 2) / 4) as u8;
        }
    }
}

/// `Atlas.mipScratchBytes`.
pub const fn mip_scratch_bytes(width: usize, height: usize) -> usize {
    (width / 2) * (height / 2) * 4 * 2
}

/// `Atlas.uploadMips`.
pub fn upload_mips(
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
    assert!(scratch.len() >= half * 2);

    // The Zig version reads back out of the scratch buffer it just wrote. The
    // Rust borrow rules do not allow that aliasing, so the current level is
    // kept in an owned copy; the bytes are identical either way.
    let mut current: Vec<u8> = pixels.to_vec();
    let mut w = width;
    let mut h = height;
    let mut level: u8 = 1;
    while level <= levels && w >= 2 && h >= 2 {
        let at = (level as usize % 2) * half;
        let target = &mut scratch[at..][..(w / 2) * (h / 2) * 4];
        downsample(&current, w, h, target);
        w /= 2;
        h /= 2;
        gl::TexSubImage2D(
            gl::TEXTURE_2D,
            level as gl::Int,
            (x >> level) as gl::Int,
            (y >> level) as gl::Int,
            w as gl::Sizei,
            h as gl::Sizei,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            target,
        );
        current.clear();
        current.extend_from_slice(target);
        level += 1;
    }
}
