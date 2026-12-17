//! Rust port of rosebed's font rendering helpers.
//!
//! Two modules of `src/render/`: the bitmap font and the text field widget.
//! The GL bindings, glyph UVs and anaglyph tint are the real `rosebed-gl`,
//! `rosebed-atlas` and `rosebed-weather-render` ports. The SDL surface handle
//! is injected through a thin local seam: the `sdl-runtime` feature supplies
//! the real `rosebed-sdl3` surface source, the default build keeps the stub.
//! The `gui` helpers stay local too (importing `rosebed-gui` would cycle,
//! since it depends on this crate).

pub mod font;
pub mod text_field;
