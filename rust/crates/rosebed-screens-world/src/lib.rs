//! Rust port of rosebed's world-selection screens.
//!
//! Four modules of `src/render/screen/`: the create-world form, the world
//! picker, the multiplayer address form and the scrolling list the picker
//! builds on. They are wired to the workspace ports of their dependencies:
//! `rosebed-gui` (gui and button), `rosebed-font` (font and text field),
//! `rosebed-atlas`, `rosebed-render-core`, `rosebed-sdl3` and `rosebed-save`.

#[cfg(test)]
mod ported_tests;

pub mod create_world;
pub mod entry;
pub mod multiplayer;
pub mod scroll_list;
pub mod select_world;
