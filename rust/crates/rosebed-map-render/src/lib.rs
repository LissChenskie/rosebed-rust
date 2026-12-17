//! Rust port of rosebed's map renderer and screenshot saver.
//!
//! Two modules of `src/render/`: drawing the held map (face, markers, label,
//! background and the matrices that pose it) and saving the framebuffer to
//! `screenshots/` as a PNG.
//!
//! The map renderer is fully on the real workspace crates. The screenshot
//! saver uses `rosebed-gl`, `rosebed-sdl3`'s time types and `rosebed-core`'s
//! zlib encoder; SDL's surface and I/O-stream handles are behind
//! `rosebed-sdl3`'s `runtime` feature (they call into SDL3), so the pure-Rust
//! surface/stream stand-ins in `screenshot` are kept, marked `PORT-STUB:`.

pub mod map_render;
pub mod screenshot;
