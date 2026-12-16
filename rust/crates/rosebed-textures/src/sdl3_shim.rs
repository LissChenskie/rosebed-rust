//! PORT-STUB: stands in for the `sdl3` binding's `surface` module that
//! `src/render/Atlas.zig` and `src/render/TextureFx.zig` import.
//!
//! Both files read a PNG from memory, convert it to `ARRAY_RGBA32` and then
//! query width/height/pixels. PNG decoding lives in the external sdl3
//! binding, so [`Surface::init_from_png_io`] reports
//! [`SurfaceError::PngDecodeUnavailable`] until it is ported; already-decoded
//! pixels can be fed through [`Surface::from_rgba32`].

pub mod surface {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PixelFormat {
        /// `SDL_PIXELFORMAT_ARRAY_RGBA32`.
        ArrayRgba32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SurfaceError {
        /// PORT-STUB: PNG decoding is not available without the sdl3 binding.
        PngDecodeUnavailable,
    }

    impl std::fmt::Display for SurfaceError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                SurfaceError::PngDecodeUnavailable => f.write_str("png decoding is not ported yet"),
            }
        }
    }

    impl std::error::Error for SurfaceError {}

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Surface {
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    }

    impl Surface {
        /// `Surface.initFromPngIo(try .initFromConstMem(data), close_io)`.
        pub fn init_from_png_io(_data: &[u8], _close_io: bool) -> Result<Surface, SurfaceError> {
            Err(SurfaceError::PngDecodeUnavailable)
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
        pub fn convert_format(&self, format: PixelFormat) -> Result<Surface, SurfaceError> {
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
