//! Rust port of rosebed's GUI rendering.
//!
//! Three modules of `src/render/`: the shared 2D GUI helpers (`gui.zig`), the
//! menu button (`button.zig`) and the pause menu (`menu.zig`).
//!
//! The external `gl`, `Atlas`, `Font`, `Textures`, `GpuMesh`, `MeshBuilder`,
//! `chunk_mesher`, `Colorizer`, `world` and `game` dependencies are not all
//! ported yet, so [`gui`] carries the smallest local shims for exactly what
//! these modules use, each marked `PORT-STUB:`.

pub mod button;
pub mod gui;
pub mod menu;
