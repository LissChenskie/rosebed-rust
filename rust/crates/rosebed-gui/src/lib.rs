//! Rust port of rosebed's GUI rendering.
//!
//! Three modules of `src/render/`: the shared 2D GUI helpers (`gui.zig`), the
//! menu button (`button.zig`) and the pause menu (`menu.zig`).
//!
//! The modules are wired to the workspace ports of their dependencies:
//! `rosebed-gl`, `rosebed-render-core`, `rosebed-atlas`, `rosebed-font`,
//! `rosebed-render-gl`, `rosebed-textures`, `rosebed-chunk-renderer`,
//! `rosebed-block`, `rosebed-chunk-mesher` and `rosebed-inventory`. The few
//! remaining adapters are marked `PORT-STUB:` with the reason.

pub mod button;
pub mod gui;
pub mod menu;
