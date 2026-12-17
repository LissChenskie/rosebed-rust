//! Rust port of rosebed's held-item, selection and sign rendering.
//!
//! [`held_item`], [`selection`] and [`sign_render`] mirror
//! `src/render/held_item.zig`, `src/render/selection.zig` and
//! `src/render/sign_render.zig` operation for operation, on the real workspace
//! ports of their dependencies (`rosebed-block`, `rosebed-item`,
//! `rosebed-inventory`, `rosebed-atlas`, `rosebed-font`, `rosebed-mob-model`,
//! `rosebed-tiles`, `rosebed-render-gl`, `rosebed-world`, `rosebed-chunk`,
//! `rosebed-light` and `rosebed-chunk-mesher`). No adapter shims are needed:
//! the mesher's `ChunkView` already reads the real `rosebed-world` world, and
//! the light engine is generic over `LightWorld`, which `rosebed-world`
//! implements for its `World`.

pub mod held_item;
pub mod selection;
pub mod sign_render;
