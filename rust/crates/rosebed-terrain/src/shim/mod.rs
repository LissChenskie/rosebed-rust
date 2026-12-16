//! Minimal local shims for the dependencies the ported modules use.
//!
//! The full ports live elsewhere (or are being ported in parallel), so this
//! module extracts only the pieces `TerrainGenerator.zig` and `generator.zig`
//! touch from their Zig dependencies. Every shim keeps the original signatures
//! and the behavior for the extracted subset; anything left out is called out
//! in a `PORT-STUB` comment.

pub mod caves;
pub mod chunk;
pub mod decorate;
pub mod density;
pub mod dungeons;
pub mod lakes;
pub mod nether_generator;
pub mod springs;
pub mod world;

/// The `anyerror` set of the Zig generation helpers, reduced to what the
/// ported code can actually produce. The shims never fail, so the set is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenError {}

impl std::fmt::Display for GenError {
    fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

impl std::error::Error for GenError {}

pub type GenResult<T> = Result<T, GenError>;
