//! Rust port of rosebed's OpenGL render glue.
//!
//! Four modules of `src/render/`: text wrapping, the shader wrapper, the
//! terrain shader sources and the biome colorizer. The external `gl`, `sdl3`,
//! `assets`, `Font` and `Atlas` dependencies are not ported yet, so each module
//! carries the smallest local shim for exactly what it uses, marked
//! `PORT-STUB:`.

pub mod text_wrap;
pub mod shader;
pub mod terrain_shader;
pub mod colorizer;
