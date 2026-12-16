//! Thin adapters between the ported terrain code and the real workspace
//! crates, plus the two local shims that cannot be replaced.
//!
//! `caves`, `lakes`, `springs`, `dungeons` and `decorate` forward to their real
//! ports in `rosebed-worldgen-features` / `rosebed-decorate`; `chunk` adapts
//! `rosebed-chunk` for an out-of-scope dependent; `bridge` holds the type
//! conversions those adapters need. `world` stays local because `rosebed-world`
//! sits above this crate, and `density` keeps the `fill` loop because the real
//! one is typed to `rosebed-worldgen`'s reduced `Block` shim.

pub(crate) mod bridge;
pub mod caves;
pub mod chunk;
pub mod decorate;
pub mod density;
pub mod dungeons;
pub mod lakes;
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
