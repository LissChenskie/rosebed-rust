//! Rust port of rosebed's map renderer and screenshot saver.
//!
//! Two modules of `src/render/`: drawing the held map (face, markers, label,
//! background and the matrices that pose it) and saving the framebuffer to
//! `screenshots/` as a PNG. The external `gl`, `sdl3`, `anaglyph`, `Font`,
//! `MeshBuilder` and `world` dependencies are not ported yet, so each module
//! carries the smallest local shim for exactly what it uses, marked
//! `PORT-STUB:`.

pub mod map_render;
pub mod screenshot;
