//! Rust port of four miscellaneous rosebed GUI screens.
//!
//! One module per Zig file: `controls`, `stats`, `texture_packs` and `title`.
//! The screens are wired to the workspace ports of their dependencies
//! (`rosebed-gui`, `rosebed-screens-world`, `rosebed-font`, `rosebed-atlas`,
//! `rosebed-textures`, `rosebed-inventory`, `rosebed-settings`,
//! `rosebed-stats`, `rosebed-sdl3`, `rosebed-gl` and `rosebed-render-core`).

pub mod controls;
pub mod stats;
pub mod texture_packs;
pub mod title;
