//! Re-export of the real `rosebed-block` registry (`src/world/block.zig`).
//!
//! `rosebed-block` now provides `Block`, `Material`, `Side`, `Bounds` and the
//! portal helpers in full, so this module is no longer a shim: it re-exports
//! them under the paths the nether code already uses.

pub use rosebed_block::block::{Block, Bounds, Material, Side, portal_bounds, portal_thickness};

/// The nether code's original name for [`portal_thickness`].
pub const PORTAL_THICKNESS: f32 = portal_thickness;
