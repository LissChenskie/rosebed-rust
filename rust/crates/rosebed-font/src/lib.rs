//! Rust port of rosebed's font rendering helpers.
//!
//! Two modules of `src/render/`: the bitmap font and the text field widget.
//! The external `gl`, `sdl3`, `Atlas`, `gui`, `chat` and `anaglyph`
//! dependencies are not all ported yet, so each module carries the smallest
//! local shim for exactly what it uses, marked `PORT-STUB:`.

pub mod font;
pub mod text_field;
