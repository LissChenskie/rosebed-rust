//! Rust port of rosebed's OpenGL render glue.
//!
//! Four modules of `src/render/`: text wrapping, the shader wrapper, the
//! terrain shader sources and the biome colorizer. The `gl` dependency is the
//! workspace `rosebed-gl` crate and the color-table PNGs come from the
//! workspace `rosebed-assets` registry. The external `sdl3`, `Font` and
//! `Atlas` dependencies are not ported yet, so those modules carry the
//! smallest local shim for exactly what they use, marked `PORT-STUB:`.

pub mod text_wrap;
pub mod shader;
pub mod terrain_shader;
pub mod colorizer;
