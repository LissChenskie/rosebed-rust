//! Minimal local shims for the dependencies the ported modules use.
//!
//! The full ports live elsewhere (or are being ported in parallel), so this
//! module extracts only the pieces `portal.zig` and `NetherGenerator.zig`
//! touch from their Zig dependencies. Every file here is a `PORT-STUB` and
//! keeps the original behavior for the extracted subset.

pub mod block;
pub mod caves;
pub mod chunk;
pub mod climate;
pub mod decorate;
pub mod density;
pub mod light;
pub mod springs;
pub mod world;
