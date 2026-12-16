//! PORT-STUB: minimal local stand-in for `src/render/Shader.zig`.
//!
//! The GL program and its uniform setters live in the unported GL layer; the
//! screens only pass the shader around, so an empty handle is enough.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader;
