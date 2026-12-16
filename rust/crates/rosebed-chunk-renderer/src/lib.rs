//! Rust port of rosebed's chunk rendering.
//!
//! Two modules of `src/render/`: the GPU mesh wrapper ([`gpu_mesh`]) and the
//! per-chunk renderer ([`chunk_renderer`]). The external `gl`, `sdl3`, `world`,
//! `chunk_mesher`, `Colorizer` and `Shader` dependencies are not all ported
//! yet, so each module carries the smallest local shim for exactly what it
//! uses, marked `PORT-STUB:`.

pub mod chunk_renderer;
pub mod gpu_mesh;
