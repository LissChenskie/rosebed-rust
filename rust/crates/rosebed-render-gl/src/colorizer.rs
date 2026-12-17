//! Port of `src/render/Colorizer.zig`.
//!
//! The classic Minecraft grass/foliage color tables: 256x256 PNGs indexed by
//! `(1 - temperature)` as the column and `(1 - temperature * humidity)` as the
//! row. The tables are borrowed with [`Cow`] so both the static empty
//! [`UNTINTED`] value and the owned tables returned by [`load`] fit.

use std::borrow::Cow;

pub const WHITE: [u8; 3] = [255, 255, 255];
pub const PINE: [u8; 3] = unpack(6396257);
pub const BIRCH: [u8; 3] = unpack(8431445);
pub const FOLIAGE_DEFAULT: [u8; 3] = unpack(4764952);

pub const TABLE_SIZE: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colorizer<'a> {
    pub grass: Cow<'a, [[u8; 3]]>,
    pub foliage: Cow<'a, [[u8; 3]]>,
}

pub const UNTINTED: Colorizer<'static> = Colorizer {
    grass: Cow::Borrowed(&[]),
    foliage: Cow::Borrowed(&[]),
};

const fn unpack(color: u32) -> [u8; 3] {
    [
        ((color >> 16) & 255) as u8,
        ((color >> 8) & 255) as u8,
        (color & 255) as u8,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorizerError {
    /// PORT-STUB: `sdl3` has no Rust port yet, so the shim surface cannot
    /// decode PNG bytes.
    PngDecodeUnavailable,
    UnexpectedColorTableSize,
    SurfaceNotAccessible,
}

impl std::fmt::Display for ColorizerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColorizerError::PngDecodeUnavailable => f.write_str("png decoding is not ported yet"),
            ColorizerError::UnexpectedColorTableSize => {
                f.write_str("unexpected color table size")
            }
            ColorizerError::SurfaceNotAccessible => f.write_str("surface not accessible"),
        }
    }
}

impl std::error::Error for ColorizerError {}

// PORT-STUB: minimal `sdl3.surface` shim, extracted from the `sdl3` bindings.
// `Colorizer.zig` reads a PNG from memory, converts it to ARRAY_RGBA32 and
// then queries width/height/pixels. The real binding is an external dependency
// that must become a Rust crate later.
pub mod sdl3 {
    pub mod surface {
        use super::super::ColorizerError;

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
            /// this reports [`ColorizerError::PngDecodeUnavailable`] until it is
            /// ported. [`Surface::from_rgba32`] feeds already-decoded pixels
            /// through the rest of the pipeline for now.
            pub fn init_from_png_io(data: &[u8]) -> Result<Surface, ColorizerError> {
                let _ = data;
                Err(ColorizerError::PngDecodeUnavailable)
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
            ) -> Result<Surface, ColorizerError> {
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

            /// `Surface.getPixels`.
            pub fn get_pixels(&self) -> Option<&[u8]> {
                Some(&self.pixels)
            }

            /// `Surface.deinit`: the pixels are owned and freed on drop.
            pub fn deinit(self) {}
        }
    }
}

/// `@intFromFloat` to `usize`: Zig's safety-checked conversion panics on
/// values that do not fit, so mirror that instead of Rust's saturating `as`.
fn int_from_float(value: f64) -> usize {
    assert!(
        value.is_finite() && value >= 0.0 && value <= usize::MAX as f64,
        "integer part of floating point value out of bounds"
    );
    value as usize
}

fn load_table(data: &[u8]) -> Result<Vec<[u8; 3]>, ColorizerError> {
    // The Zig `defer surface.deinit()` / `defer converted.deinit()` become
    // automatic drops here; `Surface` owns its pixels.
    let surface = sdl3::surface::Surface::init_from_png_io(data)?;
    table_from_surface(surface)
}

fn table_from_surface(surface: sdl3::surface::Surface) -> Result<Vec<[u8; 3]>, ColorizerError> {
    let converted = surface.convert_format(sdl3::surface::PixelFormat::ArrayRgba32)?;

    if converted.get_width() != TABLE_SIZE as u32
        || converted.get_height() != TABLE_SIZE as u32
    {
        return Err(ColorizerError::UnexpectedColorTableSize);
    }
    let pixels = converted
        .get_pixels()
        .ok_or(ColorizerError::SurfaceNotAccessible)?;

    let mut table = Vec::with_capacity(TABLE_SIZE * TABLE_SIZE);
    for index in 0..TABLE_SIZE * TABLE_SIZE {
        table.push([
            pixels[index * 4],
            pixels[index * 4 + 1],
            pixels[index * 4 + 2],
        ]);
    }
    Ok(table)
}

pub fn load() -> Result<Colorizer<'static>, ColorizerError> {
    let grass = load_table(rosebed_assets::misc::grasscolor_png.bytes)?;
    let foliage = load_table(rosebed_assets::misc::foliagecolor_png.bytes)?;
    Ok(Colorizer {
        grass: Cow::Owned(grass),
        foliage: Cow::Owned(foliage),
    })
}

fn lookup(table: &[[u8; 3]], temperature: f64, humidity: f64) -> [u8; 3] {
    if table.is_empty() {
        return WHITE;
    }
    let scaled_humidity = humidity * temperature;
    let column = int_from_float((1.0 - temperature) * 255.0);
    let row = int_from_float((1.0 - scaled_humidity) * 255.0);
    table[row << 8 | column]
}

impl Colorizer<'_> {
    /// `Colorizer.deinit`: frees the loaded tables. In Rust the owned tables
    /// are freed on drop, so this only exists for call-site parity.
    pub fn deinit(self) {}

    pub fn grass_color(&self, temperature: f64, humidity: f64) -> [u8; 3] {
        lookup(&self.grass, temperature, humidity)
    }

    pub fn foliage_color(&self, temperature: f64, humidity: f64) -> [u8; 3] {
        lookup(&self.foliage, temperature, humidity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_table() -> Vec<[u8; 3]> {
        (0..TABLE_SIZE * TABLE_SIZE)
            .map(|i| [(i >> 8) as u8, (i & 255) as u8, 0])
            .collect()
    }

    #[test]
    fn the_lookup_indexes_the_way_colorizer_grass_does() {
        let table = identity_table();
        let colorizer = Colorizer {
            grass: Cow::Borrowed(&table),
            foliage: Cow::Borrowed(&table),
        };

        assert_eq!([0, 0, 0], colorizer.grass_color(1.0, 1.0));
        assert_eq!([255, 255, 0], colorizer.grass_color(0.0, 1.0));
        assert_eq!([127, 127, 0], colorizer.grass_color(0.5, 1.0));
    }

    #[test]
    fn an_empty_table_falls_back_to_white() {
        assert_eq!(WHITE, UNTINTED.grass_color(0.5, 0.5));
        assert_eq!(WHITE, UNTINTED.foliage_color(0.5, 0.5));
    }

    #[test]
    fn the_named_tints_are_the_packed_rgb_values() {
        assert_eq!([0x61, 0x99, 0x61], PINE);
        assert_eq!([0x80, 0xA7, 0x55], BIRCH);
        assert_eq!([0x48, 0xB5, 0x18], FOLIAGE_DEFAULT);
        assert_eq!([255, 255, 255], WHITE);
    }

    #[test]
    fn load_table_keeps_the_rgb_channels_of_each_rgba_pixel() {
        let mut pixels = Vec::with_capacity(TABLE_SIZE * TABLE_SIZE * 4);
        for i in 0..TABLE_SIZE * TABLE_SIZE {
            pixels.extend_from_slice(&[(i >> 8) as u8, (i & 255) as u8, 7, 255]);
        }
        let surface = sdl3::surface::Surface::from_rgba32(
            TABLE_SIZE as u32,
            TABLE_SIZE as u32,
            pixels,
        );

        let table = table_from_surface(surface).unwrap();
        let expected: Vec<[u8; 3]> = (0..TABLE_SIZE * TABLE_SIZE)
            .map(|i| [(i >> 8) as u8, (i & 255) as u8, 7])
            .collect();
        assert_eq!(table, expected);
    }

    #[test]
    fn the_color_tables_come_from_the_assets_registry() {
        // The registry entries are the single source of the colorizer PNGs.
        assert_eq!(
            rosebed_assets::misc::grasscolor_png.path,
            "misc/grasscolor.png"
        );
        assert_eq!(
            rosebed_assets::misc::foliagecolor_png.path,
            "misc/foliagecolor.png"
        );
        if !rosebed_assets::IS_STUB {
            assert!(!rosebed_assets::misc::grasscolor_png.bytes.is_empty());
            assert!(!rosebed_assets::misc::foliagecolor_png.bytes.is_empty());
        }
    }

    #[test]
    fn load_table_rejects_a_surface_that_is_not_the_expected_size() {
        let surface = sdl3::surface::Surface::from_rgba32(128, 128, vec![0; 128 * 128 * 4]);
        assert_eq!(
            table_from_surface(surface).unwrap_err(),
            ColorizerError::UnexpectedColorTableSize
        );
    }
}
