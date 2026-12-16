// PORT-STUB: minimal local stand-in for `src/render/Atlas.zig`.
//
// Only the UV rectangle the ported renderers touch is extracted. Texture
// creation, mip levels and tile allocation need SDL3 and GL, so they stay with
// the real Atlas port.

/// `Atlas.Uv`: a rectangle in normalized atlas coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}
