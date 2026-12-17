//! Rust port of rosebed's entity renderer (`src/render/entity_render.zig`).
//!
//! [`entity_render`] mirrors the Zig module function for function. Its
//! arguments are small `Copy` render snapshots (see `src/shims/`) rather than
//! the live game objects, so an external crate cannot name them directly.
//! [`api`] is the public adapter layer: it re-exports the snapshot types used
//! by the public functions and converts the real `rosebed-entity` /
//! `rosebed-world` types onto them.

pub mod api;
pub mod entity_render;
