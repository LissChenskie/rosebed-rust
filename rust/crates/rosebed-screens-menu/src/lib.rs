//! Rust port of rosebed's menu screens.
//!
//! Covers the four Zig files `src/render/screen.zig`,
//! `src/render/screen/achievements.zig`, `src/render/screen/options.zig` and
//! `src/render/screen/video_settings.zig`.
//!
//! The screens are wired to the workspace ports of their dependencies:
//! `rosebed-gui` (`gui`, `button`), `rosebed-font`, `rosebed-atlas`,
//! `rosebed-render-core` (`MeshBuilder`), `rosebed-render-gl` (`text_wrap`),
//! `rosebed-achievements`, `rosebed-stats`, `rosebed-settings`,
//! `rosebed-inventory`, `rosebed-block` and `rosebed-gl`.

pub mod achievements;
pub mod options;
pub mod screen;
pub mod video_settings;
