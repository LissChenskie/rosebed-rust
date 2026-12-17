//! Rust port of rosebed's debug renderers.
//!
//! Two files of `src/render/`: the F3-style debug text overlay and the
//! frame-time graph. Both are wired to the workspace ports of their
//! dependencies: `gui`/`Ui` from `rosebed-gui`, `Font` from `rosebed-font`,
//! `Shader` from `rosebed-render-gl`, `MeshBuilder` from `rosebed-render-core`
//! and the `Gl` trait from `rosebed-gl`.

pub mod debug_graph;
pub mod debug_overlay;

#[cfg(test)]
mod test_support;
