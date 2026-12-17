//! Rust port of rosebed's sky rendering.
//!
//! Two modules of `src/render/`: the pure sky geometry/color math and the
//! renderer that draws it. The math helpers and the Java-compatible RNG come
//! from `rosebed-core`; the renderer is built on the workspace ports
//! `rosebed-render-core` (MeshBuilder), `rosebed-gl` (GL interface),
//! `rosebed-textures` (Textures), `rosebed-weather-render` (anaglyph),
//! `rosebed-render-gl` (Shader) and `rosebed-chunk-renderer` (GpuMesh).

pub mod sky;
pub mod sky_renderer;
