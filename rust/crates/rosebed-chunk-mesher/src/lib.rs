//! Rust port of rosebed's chunk mesher.
//!
//! [`chunk_mesher`] is the port of `src/render/chunk_mesher.zig`, backed by the
//! real workspace ports (`rosebed-block`, `rosebed-chunk`, `rosebed-world`,
//! `rosebed-light`, `rosebed-fluid`, `rosebed-atlas`, `rosebed-weather-render`
//! and `rosebed-render-gl`). [`shims`] keeps only the thin adapters that do not
//! line up one-to-one with a real crate API, each documented with the exact
//! reason it is still there.

pub mod chunk_mesher;
pub mod shims;
