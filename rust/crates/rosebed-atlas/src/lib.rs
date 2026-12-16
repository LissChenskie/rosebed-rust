//! Rust port of rosebed's render atlas.
//!
//! `src/render/Atlas.zig` packs a 16x16 grid of 16x16 tiles into one OpenGL
//! texture, keeps track of which tiles are free and generates the CPU-side mip
//! chain. The GL entry points come from the workspace `rosebed-gl` crate and
//! the anaglyph tint from `rosebed-weather-render`. The SDL surface remains a
//! thin local adapter because the real `rosebed-sdl3` surface handle is gated
//! behind its `runtime` feature; [`atlas`] carries the exact reasons, marked
//! `PORT-STUB:`.

pub mod atlas;
