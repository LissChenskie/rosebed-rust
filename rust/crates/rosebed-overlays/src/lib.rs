//! Rust port of rosebed's screen overlays.
//!
//! One module per Zig file: [`overlay`] (`src/render/overlay.zig`, the shared
//! full-screen quad draw), [`portal_overlay`], [`pumpkin_blur`] and
//! [`underwater`].
//!
//! The overlays draw through the workspace [`rosebed_gl::Gl`] trait and the
//! real `Shader` (`rosebed-render-gl`), `Atlas` (`rosebed-atlas`), `GpuMesh`
//! (`rosebed-chunk-renderer`) and `MeshBuilder` (`rosebed-render-core`) types,
//! so callers pass the same objects the rest of the render code uses.

pub mod overlay;
pub mod portal_overlay;
pub mod pumpkin_blur;
pub mod underwater;

#[cfg(test)]
pub(crate) mod test_support;

/// `std.math.clamp` as the original writes it: `@max(lower, @min(value, upper))`.
///
/// Spelled out with `min`/`max` instead of `f32::clamp` so the evaluation
/// order matches the Zig expression. For NaN the Rust `min`/`max` return the
/// other operand, so the result is the lower bound; the Zig original would
/// either propagate the NaN (crashing the later `@intFromFloat` in a safe
/// build) or clamp the same way depending on `@min`/`@max` NaN semantics.
pub(crate) fn clamp(value: f32, lower: f32, upper: f32) -> f32 {
    lower.max(value.min(upper))
}
