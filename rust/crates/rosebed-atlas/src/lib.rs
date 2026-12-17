//! Rust port of rosebed's render atlas.
//!
//! `src/render/Atlas.zig` packs a 16x16 grid of 16x16 tiles into one OpenGL
//! texture, keeps track of which tiles are free and generates the CPU-side mip
//! chain. The GL entry points come from the workspace `rosebed-gl` crate and
//! the anaglyph tint from `rosebed-weather-render`. The SDL surface is a thin
//! local adapter: enabling the `sdl-runtime` feature decodes PNGs through the
//! real `rosebed-sdl3` surface handle, while the default build keeps the
//! no-link stub. [`atlas`] carries the exact details.

pub mod atlas;
