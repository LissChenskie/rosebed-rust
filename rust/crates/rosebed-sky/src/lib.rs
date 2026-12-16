//! Rust port of rosebed's sky rendering.
//!
//! Two modules of `src/render/`: the pure sky geometry/color math and the
//! renderer that draws it. Only the math helpers and the Java-compatible RNG
//! come from `rosebed-core`; the GPU-side dependencies are not ported yet and
//! sit behind local shims marked `PORT-STUB:`.

pub mod sky;
pub mod sky_renderer;
