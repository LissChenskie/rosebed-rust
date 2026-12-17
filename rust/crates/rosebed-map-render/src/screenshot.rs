//! Port of `src/render/screenshot.zig`.
//!
//! Reads the framebuffer back with `glReadPixels`, encodes it through SDL's
//! PNG surface/stream helpers and writes it to `screenshots/<timestamp>.png`,
//! numbering repeats that land in the same second.
//!
//! `rosebed-gl` provides the GL entry points, `rosebed-sdl3` the calendar
//! time and `rosebed-core` the zlib encoder. SDL's `Surface`/`Stream` handles
//! are runtime-gated in `rosebed-sdl3` (they call into SDL3 and only exist with
//! its `runtime` feature, which needs a linked SDL3), so the pure-Rust
//! stand-ins at the bottom of this file are kept, marked `PORT-STUB:`.

use std::io::Write;
use std::path::Path;

use rosebed_gl::constants as gl;
use rosebed_gl::{GLsizei, Gl};

pub const DIR_NAME: &str = "screenshots";
pub const SAVED_PREFIX: &str = "Saved screenshot as ";
pub const FAILED_PREFIX: &str = "Failed to save: ";

pub const MAX_NAME_LEN: usize = 40;

pub fn file_name(buf: &mut [u8; MAX_NAME_LEN], at: sdl3::time::DateTime, index: u32) -> &[u8] {
    let suffix = if index == 1 {
        String::new()
    } else {
        format!("_{index}")
    };
    let text = format!(
        "{:04}-{:02}-{:02}_{:02}.{:02}.{:02}{}.png",
        at.year, at.month as u8, at.day, at.hour, at.minute, at.second, suffix
    );
    // `std.mem.print(...) catch unreachable`: the buffer is sized for the
    // longest possible name, so an overflow is a bug.
    assert!(
        text.len() <= buf.len(),
        "buffer too small for screenshot name"
    );
    buf[..text.len()].copy_from_slice(text.as_bytes());
    &buf[..text.len()]
}

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    Sdl(rosebed_sdl3::Error),
}

impl From<std::io::Error> for SaveError {
    fn from(error: std::io::Error) -> SaveError {
        SaveError::Io(error)
    }
}

impl From<rosebed_sdl3::Error> for SaveError {
    fn from(error: rosebed_sdl3::Error) -> SaveError {
        SaveError::Sdl(error)
    }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(error) => write!(f, "{error}"),
            SaveError::Sdl(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// `@intCast` to `gl.sizei`: Zig's checked narrowing, which traps on overflow.
fn gl_size(value: usize) -> GLsizei {
    GLsizei::try_from(value).expect("integer does not fit in GLsizei")
}

pub fn save(
    base: &Path,
    width: usize,
    height: usize,
    name_buf: &mut [u8; MAX_NAME_LEN],
    gl: &mut dyn Gl,
) -> Result<String, SaveError> {
    let dir = base.join(DIR_NAME);
    std::fs::create_dir_all(&dir)?;

    let mut pixels = vec![0u8; width * height * 3];

    gl.pixel_store_i(gl::PACK_ALIGNMENT, 1);
    gl.read_pixels(
        0,
        0,
        gl_size(width),
        gl_size(height),
        gl::RGB,
        gl::UNSIGNED_BYTE,
        &mut pixels,
    );

    let mut surface = sdl3::surface::Surface::init_from(
        width,
        height,
        sdl3::surface::PixelFormat::RGB24,
        &pixels,
    )?;
    surface.flip(sdl3::surface::FlipMode::VERTICAL)?;

    let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem()?;
    surface.save_png_io(&mut stream, false)?;

    let encoded_len = stream.get_size()?;
    let memory = stream
        .get_properties()?
        .dynamic_memory
        .ok_or(rosebed_sdl3::Error::Null)?;
    let encoded = &memory[..encoded_len];

    let at = sdl3::time::DateTime::from_time(sdl3::time::Time::get_current()?, true)?;
    let mut index: u32 = 1;
    loop {
        let name = file_name(name_buf, at, index);
        let name = std::str::from_utf8(name).map_err(|_| rosebed_sdl3::Error::Utf8)?;
        let path = dir.join(name);
        if std::fs::metadata(&path).is_ok() {
            index += 1;
            continue;
        }

        let mut file = std::fs::File::create(&path)?;
        file.write_all(encoded)?;
        return Ok(name.to_string());
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB shims
// ---------------------------------------------------------------------------
// `sdl3` is the external zig-sdl3 bindings. `rosebed-sdl3` ports the parts this
// module needs, but its `Surface` and `Stream` wrappers are behind the
// `runtime` feature that calls into SDL3, and `cargo test` must run without an
// SDL3 install. The always-available `time` types are re-exported from the real
// crate; the surface/stream below are the pure-Rust stand-ins.
pub mod sdl3 {
    pub use rosebed_sdl3::time;

    pub mod surface {
        use rosebed_sdl3::Error;
        pub use rosebed_sdl3::surface::{FlipMode, PixelFormat};

        use super::io_stream::Stream;

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Surface {
            width: usize,
            height: usize,
            pixels: Vec<u8>,
        }

        impl Surface {
            pub fn init_from(
                width: usize,
                height: usize,
                format: PixelFormat,
                pixels: &[u8],
            ) -> Result<Surface, Error> {
                if format != PixelFormat::RGB24 {
                    return Err(Error::sdl("unsupported surface format"));
                }
                if pixels.len() != width * height * 3 {
                    return Err(Error::sdl("pixel buffer is smaller than the surface"));
                }
                Ok(Surface {
                    width,
                    height,
                    pixels: pixels.to_vec(),
                })
            }

            /// `Surface.flip`: mirrors `SDL_FlipSurface` for the flags used
            /// here (whole rows, and whole pixels within a row).
            pub fn flip(&mut self, flip: FlipMode) -> Result<(), Error> {
                let width = self.width;
                let height = self.height;
                let stride = width * 3;
                if flip.vertical {
                    for row in 0..height / 2 {
                        let other = height - 1 - row;
                        for column in 0..stride {
                            self.pixels
                                .swap(row * stride + column, other * stride + column);
                        }
                    }
                }
                if flip.horizontal {
                    for row in 0..height {
                        for column in 0..width / 2 {
                            let other = width - 1 - column;
                            for channel in 0..3 {
                                self.pixels.swap(
                                    row * stride + column * 3 + channel,
                                    row * stride + other * 3 + channel,
                                );
                            }
                        }
                    }
                }
                Ok(())
            }

            /// `Surface.savePngIo(stream, close_io)`.
            ///
            /// `close_io` is a no-op because the Rust `Stream` owns its
            /// buffer. The PNG is real: the IDAT payload is zlib-compressed
            /// through `rosebed-core`'s port of `deflate.zig`, the same
            /// compression SDL applies.
            pub fn save_png_io(&self, stream: &mut Stream, close_io: bool) -> Result<(), Error> {
                let _ = close_io;
                let png = encode_png(self.width, self.height, &self.pixels)?;
                stream.write_all(&png);
                Ok(())
            }

            /// `Surface.deinit`: the pixels are owned and freed on drop.
            pub fn deinit(self) {}
        }

        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &byte in data {
                crc ^= u32::from(byte);
                for _ in 0..8 {
                    let mask = 0u32.wrapping_sub(crc & 1);
                    crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
            !crc
        }

        fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            let crc = crc32(&out[start..]);
            out.extend_from_slice(&crc.to_be_bytes());
        }

        /// A minimal 8-bit RGB PNG with one "none" filter byte per row.
        fn encode_png(width: usize, height: usize, rgb: &[u8]) -> Result<Vec<u8>, Error> {
            let stride = width * 3;
            let mut raw = Vec::with_capacity((stride + 1) * height);
            for row in 0..height {
                raw.push(0);
                raw.extend_from_slice(&rgb[row * stride..(row + 1) * stride]);
            }

            // SDL compresses the scanlines with zlib. `rosebed-core` already
            // ports `deflate.zig` on top of flate2, so reuse the real encoder
            // instead of writing stored (uncompressed) blocks.
            use rosebed_core::world::deflate::{self, Container};
            let zlib = deflate::compress(Container::Zlib, &raw)
                .map_err(|error| Error::sdl(error.to_string()))?;

            let mut out = Vec::new();
            out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
            let mut header = Vec::with_capacity(13);
            header.extend_from_slice(&(width as u32).to_be_bytes());
            header.extend_from_slice(&(height as u32).to_be_bytes());
            header.extend_from_slice(&[8, 2, 0, 0, 0]);
            write_chunk(&mut out, b"IHDR", &header);
            write_chunk(&mut out, b"IDAT", &zlib);
            write_chunk(&mut out, b"IEND", &[]);
            Ok(out)
        }
    }

    pub mod io_stream {
        use rosebed_sdl3::Error;

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Properties<'a> {
            /// `SDL_PROP_IOSTREAM_DYNAMIC_MEMORY_POINTER`: the stream's
            /// internal buffer.
            pub dynamic_memory: Option<&'a [u8]>,
        }

        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Stream {
            data: Vec<u8>,
        }

        impl Stream {
            pub fn init_from_dynamic_mem() -> Result<Stream, Error> {
                Ok(Stream { data: Vec::new() })
            }

            /// `Stream.deinit`: the buffer is owned and freed on drop.
            pub fn deinit(self) {}

            pub fn get_size(&self) -> Result<usize, Error> {
                Ok(self.data.len())
            }

            pub fn get_properties(&self) -> Result<Properties<'_>, Error> {
                Ok(Properties {
                    dynamic_memory: Some(&self.data),
                })
            }

            pub fn write_all(&mut self, bytes: &[u8]) {
                self.data.extend_from_slice(bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_screenshot_of_a_second_is_unnumbered_and_later_ones_count_up() {
        let at = sdl3::time::DateTime {
            year: 2010,
            month: sdl3::time::Month::June,
            day: 30,
            hour: 9,
            minute: 5,
            second: 3,
            nanosecond: 0,
            day_of_week: sdl3::time::DayOfWeek::Wednesday,
            utc_offset: 0,
        };

        let mut buf = [0u8; MAX_NAME_LEN];
        assert_eq!(file_name(&mut buf, at, 1), b"2010-06-30_09.05.03.png");
        assert_eq!(file_name(&mut buf, at, 2), b"2010-06-30_09.05.03_2.png");
    }

    #[test]
    fn file_name_zero_pads_every_field_to_its_fixed_width() {
        let at = sdl3::time::DateTime {
            year: 42,
            month: sdl3::time::Month::January,
            day: 1,
            hour: 0,
            minute: 2,
            second: 9,
            ..sdl3::time::DateTime::default()
        };
        let mut buf = [0u8; MAX_NAME_LEN];
        assert_eq!(file_name(&mut buf, at, 10), b"0042-01-01_00.02.09_10.png");
    }

    #[test]
    fn from_time_derives_civil_utc_fields_from_epoch_nanoseconds() {
        let epoch = sdl3::time::DateTime::from_time(sdl3::time::Time { value: 0 }, true).unwrap();
        assert_eq!(epoch.year, 1970);
        assert_eq!(epoch.month, sdl3::time::Month::January);
        assert_eq!(epoch.day, 1);
        assert_eq!(epoch.day_of_week, sdl3::time::DayOfWeek::Thursday);
        assert_eq!(epoch.utc_offset, 0);

        // 1234567890 s is the well-known 2009-02-13 23:31:30 UTC, a Friday.
        let known = sdl3::time::DateTime::from_time(
            sdl3::time::Time {
                value: 1_234_567_890_000_000_000,
            },
            false,
        )
        .unwrap();
        assert_eq!(
            (known.year, known.month, known.day),
            (2009, sdl3::time::Month::February, 13)
        );
        assert_eq!((known.hour, known.minute, known.second), (23, 31, 30));
        assert_eq!(known.day_of_week, sdl3::time::DayOfWeek::Friday);
    }

    #[test]
    fn flipping_a_surface_vertical_reverses_its_rows() {
        let mut surface = sdl3::surface::Surface::init_from(
            2,
            2,
            sdl3::surface::PixelFormat::RGB24,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        )
        .unwrap();
        surface.flip(sdl3::surface::FlipMode::VERTICAL).unwrap();
        let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem().unwrap();
        surface.save_png_io(&mut stream, false).unwrap();

        let properties = stream.get_properties().unwrap();
        let png = properties.dynamic_memory.unwrap();
        // Each scanline is a "none" filter byte followed by the row's pixels;
        // the second row of the original surface now comes first.
        assert_eq!(
            scanlines(png),
            [0, 7, 8, 9, 10, 11, 12, 0, 1, 2, 3, 4, 5, 6]
        );
    }

    /// The IDAT payload of an encoded PNG.
    fn idat(png: &[u8]) -> &[u8] {
        let start = png.windows(4).position(|window| window == b"IDAT").unwrap();
        let length = u32::from_be_bytes(png[start - 4..start].try_into().unwrap()) as usize;
        &png[start + 4..start + 4 + length]
    }

    /// The filtered scanlines behind an encoded PNG.
    fn scanlines(png: &[u8]) -> Vec<u8> {
        rosebed_core::world::deflate::decompress(
            rosebed_core::world::deflate::Container::Zlib,
            idat(png),
            usize::MAX,
        )
        .unwrap()
    }

    #[test]
    fn a_saved_surface_streams_a_png_with_its_dimensions() {
        let surface = sdl3::surface::Surface::init_from(
            2,
            1,
            sdl3::surface::PixelFormat::RGB24,
            &[1, 2, 3, 4, 5, 6],
        )
        .unwrap();
        let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem().unwrap();
        surface.save_png_io(&mut stream, false).unwrap();

        let properties = stream.get_properties().unwrap();
        let png = properties.dynamic_memory.unwrap();
        assert_eq!(stream.get_size().unwrap(), png.len());
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        // IDAT: a real zlib stream holding the one filtered row.
        assert_eq!(scanlines(png), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(
            &png[png.len() - 8..],
            &[b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
        );
    }

    #[test]
    fn a_saved_png_compresses_its_scanlines() {
        let width = 128;
        let height = 128;
        let pixels = vec![42u8; width * height * 3];
        let surface = sdl3::surface::Surface::init_from(
            width,
            height,
            sdl3::surface::PixelFormat::RGB24,
            &pixels,
        )
        .unwrap();
        let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem().unwrap();
        surface.save_png_io(&mut stream, false).unwrap();

        // The raw scanlines are width * height * 3 + height bytes; zlib
        // shrinks a constant image far below that. Stored blocks could not.
        assert!(stream.get_size().unwrap() < width * height * 3);
    }
}
