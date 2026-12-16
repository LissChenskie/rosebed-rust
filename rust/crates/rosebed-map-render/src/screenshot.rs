//! Port of `src/render/screenshot.zig`.
//!
//! Reads the framebuffer back with `glReadPixels`, encodes it through SDL's
//! PNG surface/stream helpers and writes it to `screenshots/<timestamp>.png`,
//! numbering repeats that land in the same second.

use std::io::Write;
use std::path::Path;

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
    SdlError,
}

impl From<std::io::Error> for SaveError {
    fn from(error: std::io::Error) -> SaveError {
        SaveError::Io(error)
    }
}

impl From<sdl3::SdlError> for SaveError {
    fn from(_error: sdl3::SdlError) -> SaveError {
        SaveError::SdlError
    }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(error) => write!(f, "{error}"),
            SaveError::SdlError => f.write_str("SDL error"),
        }
    }
}

impl std::error::Error for SaveError {}

/// `@intCast` to `gl.sizei`: Zig's checked narrowing, which traps on overflow.
fn gl_size(value: usize) -> gl::GlSizei {
    gl::GlSizei::try_from(value).expect("integer does not fit in GLsizei")
}

pub fn save(
    base: &Path,
    width: usize,
    height: usize,
    name_buf: &mut [u8; MAX_NAME_LEN],
    gl: &mut dyn gl::Gl,
) -> Result<String, SaveError> {
    let dir = base.join(DIR_NAME);
    std::fs::create_dir_all(&dir)?;

    let mut pixels = vec![0u8; width * height * 3];

    gl.pixel_storei(gl::PACK_ALIGNMENT, 1);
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
        sdl3::surface::PixelFormat::ArrayRgb24,
        &pixels,
    )?;
    surface.flip(sdl3::surface::Flip {
        vertical: true,
        ..sdl3::surface::Flip::default()
    })?;

    let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem()?;
    surface.save_png_io(&mut stream, false)?;

    let encoded_len = stream.get_size()?;
    let memory = stream
        .get_properties()?
        .dynamic_memory
        .ok_or(SaveError::SdlError)?;
    let encoded = &memory[..encoded_len];

    let at = sdl3::time::DateTime::from_time(sdl3::time::Time::get_current()?, true)?;
    let mut index: u32 = 1;
    loop {
        let name = file_name(name_buf, at, index);
        let name = std::str::from_utf8(name).map_err(|_| SaveError::SdlError)?;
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
//
// `gl` and `sdl3` are external dependencies that are not ported yet. Each stub
// below extracts only the surface `screenshot.zig` touches.
// ---------------------------------------------------------------------------

/// PORT-STUB: minimal `gl` shim. The OpenGL bindings are generated from the GL
/// headers and are not ported; this trait extracts exactly the entry points
/// `screenshot.zig` calls, with the same names in snake_case.
pub mod gl {
    pub type GlInt = i32;
    pub type GlEnum = u32;
    pub type GlSizei = i32;

    pub const PACK_ALIGNMENT: GlEnum = 0x0D05;
    pub const RGB: GlEnum = 0x1907;
    pub const UNSIGNED_BYTE: GlEnum = 0x1401;

    pub trait Gl {
        fn pixel_storei(&mut self, pname: GlEnum, param: GlInt);
        #[allow(clippy::too_many_arguments)]
        fn read_pixels(
            &mut self,
            x: GlInt,
            y: GlInt,
            width: GlSizei,
            height: GlSizei,
            format: GlEnum,
            ty: GlEnum,
            pixels: &mut [u8],
        );
    }
}

/// PORT-STUB: minimal `sdl3` shim, extracted from the external zig-sdl3
/// bindings. Only `time.DateTime`, `time.Time`, `surface.Surface` and
/// `io_stream.Stream` are covered, and PNG encoding is done locally because
/// SDL's zlib-backed encoder is not available.
pub mod sdl3 {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SdlError;

    impl std::fmt::Display for SdlError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("SDL error")
        }
    }

    impl std::error::Error for SdlError {}

    pub mod time {
        use super::SdlError;

        #[repr(u8)]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum Month {
            #[default]
            January = 1,
            February = 2,
            March = 3,
            April = 4,
            May = 5,
            June = 6,
            July = 7,
            August = 8,
            September = 9,
            October = 10,
            November = 11,
            December = 12,
        }

        impl Month {
            fn from_u8(value: u8) -> Month {
                match value {
                    1 => Month::January,
                    2 => Month::February,
                    3 => Month::March,
                    4 => Month::April,
                    5 => Month::May,
                    6 => Month::June,
                    7 => Month::July,
                    8 => Month::August,
                    9 => Month::September,
                    10 => Month::October,
                    11 => Month::November,
                    12 => Month::December,
                    _ => panic!("invalid month"),
                }
            }
        }

        #[repr(u8)]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum DayOfWeek {
            #[default]
            Sunday = 0,
            Monday = 1,
            Tuesday = 2,
            Wednesday = 3,
            Thursday = 4,
            Friday = 5,
            Saturday = 6,
        }

        impl DayOfWeek {
            fn from_u8(value: u8) -> DayOfWeek {
                match value {
                    0 => DayOfWeek::Sunday,
                    1 => DayOfWeek::Monday,
                    2 => DayOfWeek::Tuesday,
                    3 => DayOfWeek::Wednesday,
                    4 => DayOfWeek::Thursday,
                    5 => DayOfWeek::Friday,
                    6 => DayOfWeek::Saturday,
                    _ => panic!("invalid day of week"),
                }
            }
        }

        /// `SDL_DateTime`, field for field.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct DateTime {
            pub year: i32,
            pub month: Month,
            pub day: i32,
            pub hour: i32,
            pub minute: i32,
            pub second: i32,
            pub nanosecond: i32,
            pub day_of_week: DayOfWeek,
            pub utc_offset: i32,
        }

        /// `SDL_Time`: nanoseconds since the Unix epoch.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Time {
            pub value: i64,
        }

        impl Time {
            /// `Time.getCurrent`.
            pub fn get_current() -> Result<Time, SdlError> {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| SdlError)?;
                Ok(Time {
                    value: now.as_nanos() as i64,
                })
            }
        }

        impl DateTime {
            /// `DateTime.fromTime(time, local)`.
            ///
            /// PORT-STUB: converting to the local timezone needs SDL's
            /// platform clock, which is not ported; the shim always reports
            /// UTC fields with `utc_offset` 0 and ignores `local`.
            pub fn from_time(time: Time, local: bool) -> Result<DateTime, SdlError> {
                let _ = local;
                let seconds = time.value.div_euclid(1_000_000_000);
                let nanosecond = time.value.rem_euclid(1_000_000_000) as i32;
                let days = seconds.div_euclid(86_400);
                let seconds_of_day = seconds.rem_euclid(86_400);
                let (year, month, day) = civil_from_days(days);
                Ok(DateTime {
                    year,
                    month,
                    day,
                    hour: (seconds_of_day / 3600) as i32,
                    minute: (seconds_of_day % 3600 / 60) as i32,
                    second: (seconds_of_day % 60) as i32,
                    nanosecond,
                    day_of_week: DayOfWeek::from_u8((days + 4).rem_euclid(7) as u8),
                    utc_offset: 0,
                })
            }
        }

        /// Howard Hinnant's `civil_from_days`, with 1970-01-01 as day 0.
        fn civil_from_days(days: i64) -> (i32, Month, i32) {
            let z = days + 719_468;
            let era = z.div_euclid(146_097);
            let doe = z.rem_euclid(146_097);
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let y = yoe + era * 400;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let day = doy - (153 * mp + 2) / 5 + 1;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            let year = if month <= 2 { y + 1 } else { y };
            (year as i32, Month::from_u8(month as u8), day as i32)
        }
    }

    pub mod surface {
        use super::SdlError;
        use super::io_stream::Stream;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum PixelFormat {
            /// `SDL_PIXELFORMAT_ARRAY_RGB24`.
            ArrayRgb24,
        }

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Flip {
            pub vertical: bool,
            pub horizontal: bool,
        }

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
            ) -> Result<Surface, SdlError> {
                match format {
                    PixelFormat::ArrayRgb24 => {}
                }
                if pixels.len() != width * height * 3 {
                    return Err(SdlError);
                }
                Ok(Surface {
                    width,
                    height,
                    pixels: pixels.to_vec(),
                })
            }

            /// `Surface.flip`: mirrors `SDL_FlipSurface` for the flags used
            /// here (whole rows, and whole pixels within a row).
            pub fn flip(&mut self, flip: Flip) -> Result<(), SdlError> {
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
            /// PORT-STUB: SDL encodes with zlib; the shim writes a valid PNG
            /// using stored (uncompressed) deflate blocks instead, so the file
            /// is readable but not byte-identical to SDL's output. `close_io`
            /// is a no-op because the Rust `Stream` owns its buffer.
            pub fn save_png_io(&self, stream: &mut Stream, close_io: bool) -> Result<(), SdlError> {
                let _ = close_io;
                stream.write_all(&encode_png(self.width, self.height, &self.pixels));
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

        fn adler32(data: &[u8]) -> u32 {
            let mut a = 1u32;
            let mut b = 0u32;
            for &byte in data {
                a = (a + u32::from(byte)) % 65_521;
                b = (b + a) % 65_521;
            }
            (b << 16) | a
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
        fn encode_png(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
            let stride = width * 3;
            let mut raw = Vec::with_capacity((stride + 1) * height);
            for row in 0..height {
                raw.push(0);
                raw.extend_from_slice(&rgb[row * stride..(row + 1) * stride]);
            }

            // zlib stream: header, stored deflate blocks, Adler-32.
            let mut zlib = vec![0x78, 0x01];
            if raw.is_empty() {
                zlib.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
            }
            let mut offset = 0;
            while offset < raw.len() {
                let chunk = (raw.len() - offset).min(0xFFFF);
                let final_block = offset + chunk == raw.len();
                zlib.push(u8::from(final_block));
                zlib.extend_from_slice(&(chunk as u16).to_le_bytes());
                zlib.extend_from_slice(&(!(chunk as u16)).to_le_bytes());
                zlib.extend_from_slice(&raw[offset..offset + chunk]);
                offset += chunk;
            }
            zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

            let mut out = Vec::new();
            out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
            let mut header = Vec::with_capacity(13);
            header.extend_from_slice(&(width as u32).to_be_bytes());
            header.extend_from_slice(&(height as u32).to_be_bytes());
            header.extend_from_slice(&[8, 2, 0, 0, 0]);
            write_chunk(&mut out, b"IHDR", &header);
            write_chunk(&mut out, b"IDAT", &zlib);
            write_chunk(&mut out, b"IEND", &[]);
            out
        }
    }

    pub mod io_stream {
        use super::SdlError;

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
            pub fn init_from_dynamic_mem() -> Result<Stream, SdlError> {
                Ok(Stream { data: Vec::new() })
            }

            /// `Stream.deinit`: the buffer is owned and freed on drop.
            pub fn deinit(self) {}

            pub fn get_size(&self) -> Result<usize, SdlError> {
                Ok(self.data.len())
            }

            pub fn get_properties(&self) -> Result<Properties<'_>, SdlError> {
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
            sdl3::surface::PixelFormat::ArrayRgb24,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        )
        .unwrap();
        surface
            .flip(sdl3::surface::Flip {
                vertical: true,
                horizontal: false,
            })
            .unwrap();
        let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem().unwrap();
        surface.save_png_io(&mut stream, false).unwrap();

        let properties = stream.get_properties().unwrap();
        let png = properties.dynamic_memory.unwrap();
        // The second row's pixels come first in the raw scanlines.
        assert!(png.windows(6).any(|window| window == [7, 8, 9, 10, 11, 12]));
        let first = png
            .windows(6)
            .position(|window| window == [1, 2, 3, 4, 5, 6])
            .unwrap();
        let second = png
            .windows(6)
            .position(|window| window == [7, 8, 9, 10, 11, 12])
            .unwrap();
        assert!(second < first);
    }

    #[test]
    fn a_saved_surface_streams_a_png_with_its_dimensions() {
        let surface = sdl3::surface::Surface::init_from(
            2,
            1,
            sdl3::surface::PixelFormat::ArrayRgb24,
            &[1, 2, 3, 4, 5, 6],
        )
        .unwrap();
        let mut stream = sdl3::io_stream::Stream::init_from_dynamic_mem().unwrap();
        surface.save_png_io(&mut stream, false).unwrap();

        assert_eq!(stream.get_size().unwrap(), 8 + 25 + 30 + 12);
        let properties = stream.get_properties().unwrap();
        let png = properties.dynamic_memory.unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        // IDAT: zlib header, one stored block holding the filtered row.
        let idat = png.windows(4).position(|window| window == b"IDAT").unwrap();
        assert_eq!(
            &png[idat + 4..idat + 4 + 14],
            &[0x78, 0x01, 0x01, 7, 0, 0xF8, 0xFF, 0, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            &png[png.len() - 8..],
            &[b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
        );
    }
}
