//! Rust port of rosebed's simple GUI screens.
//!
//! Five screens of `src/render/screen/`: the confirm prompt, the death screen,
//! the sign editor, the loading screen and the Mojang splash. They are wired to
//! the workspace ports of their dependencies: `rosebed-gui` (gui and button),
//! `rosebed-font`, `rosebed-atlas`, `rosebed-render-gl` (shader), `rosebed-gl`,
//! `rosebed-held-item` (sign_render), `rosebed-block` and `rosebed-tiles` (the
//! world sign state), plus `rosebed-render-core` and `rosebed-core`.

pub mod confirm;
pub mod death;
pub mod edit_sign;
pub mod loading;
pub mod mojang;

#[cfg(test)]
mod gui_tests;
