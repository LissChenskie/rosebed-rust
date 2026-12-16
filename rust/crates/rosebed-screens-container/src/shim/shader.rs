//! PORT-STUB: stands in for `src/render/Shader.zig`.
//!
//! A program handle with uniform setters; the container screens only hand it
//! to the gui draw helpers, so the setters are no-ops here.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader;

impl Shader {
    pub fn use_(&self) {}
}
