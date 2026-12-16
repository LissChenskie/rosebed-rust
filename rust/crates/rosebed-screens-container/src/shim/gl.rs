//! PORT-STUB: stands in for the `gl` bindings.
//!
//! The container screens only clear/enable/disable the depth test around the
//! player preview; the real calls live in rosebed-render-gl, so these are
//! no-ops with the original constants.

pub const DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const BLEND: u32 = 0x0BE2;
pub const SRC_ALPHA: u32 = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;

pub fn clear(_mask: u32) {}

pub fn enable(_cap: u32) {}

pub fn disable(_cap: u32) {}

pub fn blend_func(_src: u32, _dst: u32) {}
