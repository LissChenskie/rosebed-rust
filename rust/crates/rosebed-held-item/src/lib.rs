//! Rust port of rosebed's held-item, selection and sign rendering.
//!
//! [`held_item`], [`selection`] and [`sign_render`] mirror
//! `src/render/held_item.zig`, `src/render/selection.zig` and
//! `src/render/sign_render.zig` operation for operation. The [`shims`] module
//! holds local `PORT-STUB` extractions of the not-yet-ported pieces those
//! files depend on (the world/block id space, the chunk mesher, the atlas,
//! the font, the mob model and the colour tables), so this crate stays
//! standalone while those ports are done in parallel elsewhere.

pub mod held_item;
pub mod selection;
pub mod sign_render;

pub mod shims;
