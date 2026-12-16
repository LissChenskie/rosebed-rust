//! Rust port of rosebed's screen overlays.
//!
//! One module per Zig file: [`overlay`] (`src/render/overlay.zig`, the shared
//! full-screen quad draw), [`portal_overlay`], [`pumpkin_blur`] and
//! [`underwater`].
//!
//! The overlays draw through `gl`, `Atlas`, `GpuMesh`, `MeshBuilder`, `Shader`
//! and `TextureFx`, none of which are ported yet in this crate's dependency
//! set. [`shims`] carries the smallest local extraction of exactly what these
//! modules use, each marked `PORT-STUB:`.

pub mod overlay;
pub mod portal_overlay;
pub mod pumpkin_blur;
pub mod underwater;

pub mod shims;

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
