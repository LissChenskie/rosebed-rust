//! PORT-STUB: minimal `Atlas` shim, extracted from `src/render/Atlas.zig`.
//!
//! Only the `Uv` rectangle and the GL texture handle that `Atlas.bind` uses are
//! covered; atlas loading, mipmaps and free-tile bookkeeping are not ported.

use super::gl::{self, Gl};

/// `Atlas.Uv`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// PORT-STUB: subset of `Atlas`. The pixels, filter state and tile set are
/// dropped until the atlas and gl crates land; only the texture name remains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    /// `texture: gl.uint`.
    pub texture: u32,
}

impl Atlas {
    /// `Atlas.bind`.
    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
    }
}
