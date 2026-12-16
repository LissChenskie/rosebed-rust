//! PORT-STUB: minimal `Shader` shim, extracted from `src/render/Shader.zig`.
//!
//! Uniform uploads are GL-side and not ported, so the setters keep the
//! original names and arguments but do nothing until the gl crate lands.
//! Only the uniforms these five screens set are listed.

/// PORT-STUB: subset of `Shader`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader {
    /// `program: gl.uint`.
    pub program: u32,
}

/// PORT-STUB: subset of `Shader.Uniform`, in the original declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uniform {
    UAlphaTest,
    UAtlas,
    UFogEnabled,
    UTextured,
    UTint,
    UViewProj,
}

impl Shader {
    /// `Shader.use`.
    pub fn use_program(&self) {}

    /// `Shader.setInt`.
    pub fn set_int(&self, _name: Uniform, _value: i32) {}

    /// `Shader.setVec4`.
    pub fn set_vec4(&self, _name: Uniform, _value: [f32; 4]) {}

    /// `Shader.setMat4`.
    pub fn set_mat4(&self, _name: Uniform, _value: [f32; 16]) {}
}
