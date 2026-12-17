//! Rust port of rosebed's font rendering helpers.
//!
//! Two modules of `src/render/`: the bitmap font and the text field widget.
//! The GL bindings, glyph UVs and anaglyph tint are the real `rosebed-gl`,
//! `rosebed-atlas` and `rosebed-weather-render` ports. Two pieces stay thin
//! local adapters marked `PORT-STUB:`: the SDL surface handle (runtime-gated
//! in `rosebed-sdl3`) and the `gui` helpers (importing `rosebed-gui` would
//! cycle, since it depends on this crate).

pub mod font;
pub mod text_field;
