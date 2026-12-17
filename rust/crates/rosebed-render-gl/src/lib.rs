//! Rust port of rosebed's OpenGL render glue.
//!
//! Four modules of `src/render/`: text wrapping, the shader wrapper, the
//! terrain shader sources and the biome colorizer. The `gl` dependency is the
//! workspace `rosebed-gl` crate and the color-table PNGs come from the
//! workspace `rosebed-assets` registry. The `Font` and `Atlas` dependencies
//! stay local shims for exactly what these modules use; the `sdl3` surface is
//! a stub by default and decodes through the real `rosebed-sdl3` handle when
//! the `sdl-runtime` feature is enabled.

pub mod text_wrap;
pub mod shader;
pub mod terrain_shader;
pub mod colorizer;
