//! PORT-STUB: minimal extraction of the generated `gl` OpenGL bindings.
//!
//! The Zig sources call the global `gl` namespace directly. The bindings are
//! external and not ported, so the entry points these five screens (and the
//! `gui`/`button` shims) touch are collected in the [`Gl`] trait under the same
//! names in snake_case. A real implementation arrives with the Rust gl crate.

/// `gl.DEPTH_TEST`.
pub const DEPTH_TEST: u32 = 0x0B71;
/// `gl.BLEND`.
pub const BLEND: u32 = 0x0BE2;
/// `gl.SRC_ALPHA`.
pub const SRC_ALPHA: u32 = 0x0302;
/// `gl.ONE_MINUS_SRC_ALPHA`.
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
/// `gl.TEXTURE0`.
pub const TEXTURE0: u32 = 0x84C0;
/// `gl.TEXTURE_2D`.
pub const TEXTURE_2D: u32 = 0x0DE1;

/// The GL entry points the ported screens call, with the original names.
pub trait Gl {
    fn disable(&mut self, cap: u32);
    fn enable(&mut self, cap: u32);
    fn blend_func(&mut self, sfactor: u32, dfactor: u32);
    fn active_texture(&mut self, texture: u32);
    fn bind_texture(&mut self, target: u32, texture: u32);
}

/// A [`Gl`] that swallows every call, for code paths that only need the mesh
/// side of a screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullGl;

impl Gl for NullGl {
    fn disable(&mut self, _cap: u32) {}
    fn enable(&mut self, _cap: u32) {}
    fn blend_func(&mut self, _sfactor: u32, _dfactor: u32) {}
    fn active_texture(&mut self, _texture: u32) {}
    fn bind_texture(&mut self, _target: u32, _texture: u32) {}
}
