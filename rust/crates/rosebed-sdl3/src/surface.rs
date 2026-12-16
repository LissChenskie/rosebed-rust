//! Image surfaces, mirroring `sdl3.surface.Surface`.
//!
//! The pure format/flip types are always available; the [`Surface`] handle
//! needs the `runtime` feature.

#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::pixels::SDL_PixelFormat;
use sdl3_sys::surface::SDL_FlipMode;

/// A pixel format (`SDL_PixelFormat`). The names mirror the Zig constants
/// (`.array_rgb_24`, `.array_rgba_32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PixelFormat(pub SDL_PixelFormat);

impl PixelFormat {
    pub const RGB24: PixelFormat = PixelFormat(SDL_PixelFormat::RGB24);
    pub const RGBA32: PixelFormat = PixelFormat(SDL_PixelFormat::RGBA32);
    pub const ARGB8888: PixelFormat = PixelFormat(SDL_PixelFormat::ARGB8888);

    /// Bytes per pixel, from SDL's format description.
    pub fn bytes_per_pixel(self) -> u8 {
        sdl3_sys::pixels::SDL_BYTESPERPIXEL(self.0)
    }

    /// Bits per pixel.
    pub fn bits_per_pixel(self) -> u8 {
        sdl3_sys::pixels::SDL_BITSPERPIXEL(self.0)
    }

    pub fn raw(self) -> SDL_PixelFormat {
        self.0
    }
}

impl From<SDL_PixelFormat> for PixelFormat {
    fn from(raw: SDL_PixelFormat) -> Self {
        PixelFormat(raw)
    }
}

/// Which axes to flip (Zig: `. { .vertical = true }`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FlipMode {
    pub vertical: bool,
    pub horizontal: bool,
}

impl FlipMode {
    pub const NONE: FlipMode = FlipMode { vertical: false, horizontal: false };
    pub const VERTICAL: FlipMode = FlipMode { vertical: true, horizontal: false };
    pub const HORIZONTAL: FlipMode = FlipMode { vertical: false, horizontal: true };
    pub const BOTH: FlipMode = FlipMode { vertical: true, horizontal: true };

    pub fn to_sdl(self) -> SDL_FlipMode {
        match (self.horizontal, self.vertical) {
            (false, false) => SDL_FlipMode(0),
            (false, true) => SDL_FlipMode::VERTICAL,
            (true, false) => SDL_FlipMode::HORIZONTAL,
            (true, true) => SDL_FlipMode::HORIZONTAL_AND_VERTICAL,
        }
    }
}

/// An SDL surface. Destroyed on drop.
#[cfg(feature = "runtime")]
pub struct Surface {
    raw: *mut sdl3_sys::surface::SDL_Surface,
}

#[cfg(feature = "runtime")]
impl Surface {
    /// Decodes a PNG from an I/O stream (`Surface.initFromPngIo(stream, true)`).
    ///
    /// When `close_io` is true SDL takes ownership of the stream and closes it.
    pub fn from_png_io(stream: crate::iostream::Stream, close_io: bool) -> Result<Self> {
        let raw_stream = if close_io { stream.into_raw() } else { stream.raw() };
        // SAFETY: raw_stream is a live stream for the duration of the call.
        let raw = unsafe { sdl3_sys::surface::SDL_LoadPNG_IO(raw_stream, close_io) };
        Self::from_raw(raw)
    }

    /// Copies pixels into a new surface (`Surface.initFrom(w, h, fmt, pixels)`).
    ///
    /// Unlike `SDL_CreateSurfaceFrom`, the surface owns its pixels, so the
    /// caller's buffer does not need to outlive it.
    pub fn from_pixels(
        width: u32,
        height: u32,
        format: PixelFormat,
        pixels: &[u8],
    ) -> Result<Self> {
        let bytes_per_pixel = format.bytes_per_pixel() as usize;
        let row_bytes = width as usize * bytes_per_pixel;
        if bytes_per_pixel == 0
            || width == 0
            || height == 0
            || pixels.len() < row_bytes * height as usize
        {
            return Err(crate::Error::sdl("pixel buffer is smaller than the surface"));
        }
        // SAFETY: dimensions fit c_int by construction below.
        let raw = unsafe {
            sdl3_sys::surface::SDL_CreateSurface(
                width.min(i32::MAX as u32) as i32,
                height.min(i32::MAX as u32) as i32,
                format.raw(),
            )
        };
        let surface = Self::from_raw(raw)?;
        // SAFETY: SDL created a surface with `height` rows of at least
        // `pitch` bytes, and the source has row_bytes * height bytes.
        unsafe {
            let dst = (*surface.raw).pixels.cast::<u8>();
            let pitch = (*surface.raw).pitch as usize;
            for row in 0..height as usize {
                std::ptr::copy_nonoverlapping(
                    pixels.as_ptr().add(row * row_bytes),
                    dst.add(row * pitch),
                    row_bytes,
                );
            }
        }
        Ok(surface)
    }

    fn from_raw(raw: *mut sdl3_sys::surface::SDL_Surface) -> Result<Self> {
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Converts to another pixel format (`surface.convertFormat(fmt)`).
    pub fn convert_format(&self, format: PixelFormat) -> Result<Self> {
        // SAFETY: self.raw is a live surface.
        Self::from_raw(unsafe {
            sdl3_sys::surface::SDL_ConvertSurface(self.raw, format.raw())
        })
    }

    /// Flips the surface in place (`surface.flip(.{ .vertical = true })`).
    pub fn flip(&mut self, mode: FlipMode) -> Result<()> {
        // SAFETY: self.raw is a live surface.
        if unsafe { sdl3_sys::surface::SDL_FlipSurface(self.raw, mode.to_sdl()) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Encodes the surface as PNG into a stream (`surface.savePngIo(stream, close)`).
    ///
    /// When `close_io` is true SDL takes ownership of the stream.
    pub fn save_png_io(&self, stream: crate::iostream::Stream, close_io: bool) -> Result<()> {
        let raw_stream = if close_io { stream.into_raw() } else { stream.raw() };
        // SAFETY: self.raw and raw_stream are live for the call.
        if unsafe { sdl3_sys::surface::SDL_SavePNG_IO(self.raw, raw_stream, close_io) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    pub fn width(&self) -> u32 {
        // SAFETY: self.raw is live and the fields are read-only.
        unsafe { (*self.raw).w.max(0) as u32 }
    }

    pub fn height(&self) -> u32 {
        // SAFETY: self.raw is live and the fields are read-only.
        unsafe { (*self.raw).h.max(0) as u32 }
    }

    pub fn pitch(&self) -> u32 {
        // SAFETY: self.raw is live and the fields are read-only.
        unsafe { (*self.raw).pitch.max(0) as u32 }
    }

    pub fn format(&self) -> PixelFormat {
        // SAFETY: self.raw is live and the fields are read-only.
        PixelFormat(unsafe { (*self.raw).format })
    }

    pub fn raw(&self) -> *mut sdl3_sys::surface::SDL_Surface {
        self.raw
    }
}

#[cfg(feature = "runtime")]
impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: self.raw came from an SDL surface constructor and is freed once.
        unsafe { sdl3_sys::surface::SDL_DestroySurface(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flip_modes_map_to_sdl() {
        assert_eq!(FlipMode::NONE.to_sdl().0, 0);
        assert_eq!(FlipMode::VERTICAL.to_sdl(), SDL_FlipMode::VERTICAL);
        assert_eq!(FlipMode::HORIZONTAL.to_sdl(), SDL_FlipMode::HORIZONTAL);
        assert_eq!(
            FlipMode::BOTH.to_sdl(),
            SDL_FlipMode::HORIZONTAL_AND_VERTICAL
        );
    }

    #[test]
    fn pixel_formats_know_their_size() {
        assert_eq!(PixelFormat::RGB24.bytes_per_pixel(), 3);
        assert_eq!(PixelFormat::RGBA32.bytes_per_pixel(), 4);
        assert_eq!(PixelFormat::ARGB8888.bytes_per_pixel(), 4);
        assert_eq!(PixelFormat::RGB24.bits_per_pixel(), 24);
    }

    #[test]
    fn distinct_formats_stay_distinct() {
        assert_ne!(PixelFormat::RGB24, PixelFormat::RGBA32);
        assert_eq!(PixelFormat::from(SDL_PixelFormat::RGBA32), PixelFormat::RGBA32);
    }
}
