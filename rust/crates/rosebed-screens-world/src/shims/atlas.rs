//! PORT-STUB: minimal local stand-in for `src/render/Atlas.zig`.
//!
//! Only the UV type and an empty texture handle are extracted: the four
//! ported screens use `Atlas.Uv` for their meshes and pass atlases around as
//! textures, which this crate never draws.

/// A sub-rectangle of an atlas in normalized texture coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// PORT-STUB: the texture handle lives in the unported GL layer, so the atlas
/// carries no state here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas;

impl Atlas {
    /// PORT-STUB: binding a texture is a no-op without the GL layer.
    pub fn bind(&self) {}
}
