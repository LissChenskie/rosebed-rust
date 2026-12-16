//! Rust port of rosebed's chunk rendering.
//!
//! Two modules of `src/render/`: the GPU mesh wrapper ([`gpu_mesh`]) and the
//! per-chunk renderer ([`chunk_renderer`]). Both are built on the workspace
//! `rosebed-gl`, `rosebed-world`, `rosebed-chunk`, `rosebed-sdl3`,
//! `rosebed-render-gl`, `rosebed-chunk-mesher` and `rosebed-render-core` ports.
//! The only remaining adapters, marked `PORT-STUB:` with the exact reason, are
//! the mesher call in [`chunk_renderer::chunk_mesher`] and the rebuild-deadline
//! clock.

pub mod chunk_renderer;
pub mod gpu_mesh;
