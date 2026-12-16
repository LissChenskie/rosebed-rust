//! Rust port of rosebed's debug renderers.
//!
//! Two files of `src/render/`: the F3-style debug text overlay and the
//! frame-time graph. Both talk to modules that are not ported yet, so the
//! smallest stand-ins live in [`shim`], each marked `PORT-STUB:`.

pub mod debug_graph;
pub mod debug_overlay;
pub mod shim;
