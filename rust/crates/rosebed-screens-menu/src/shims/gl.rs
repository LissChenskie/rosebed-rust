//! PORT-STUB: minimal stand-in for the `gl` OpenGL binding module.
//!
//! The menu screens only issue state changes (scissor, blend, depth test), so
//! every entry point is a no-op here; there is no GL context in this crate.

pub const SCISSOR_TEST: u32 = 0x0C11;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const BLEND: u32 = 0x0BE2;
pub const SRC_ALPHA: u32 = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;

pub fn enable(_cap: u32) {}

pub fn disable(_cap: u32) {}

pub fn blend_func(_source_factor: u32, _destination_factor: u32) {}

pub fn scissor(_x: i32, _y: i32, _width: i32, _height: i32) {}
