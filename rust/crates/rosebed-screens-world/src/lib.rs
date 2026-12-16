//! Rust port of rosebed's world-selection screens.
//!
//! Four modules of `src/render/screen/`: the create-world form, the world
//! picker, the multiplayer address form and the scrolling list the picker
//! builds on. Several of their imports are still being ported elsewhere, so
//! [`shims`] carries the smallest local stand-ins for exactly what these files
//! use, each marked `PORT-STUB:`.

pub mod create_world;
pub mod multiplayer;
pub mod scroll_list;
pub mod select_world;

pub mod shims;
