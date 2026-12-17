//! Rust port of rosebed's render-side weather helpers.
//!
//! Three modules of `src/render/`: the lightning bolt mesh ([`lightning`]),
//! the rain and snow columns ([`weather`]) and the anaglyph stereo passes
//! ([`anaglyph`]). Built on the real workspace ports: `rosebed-gl` for the GL
//! entry points, `rosebed-render-core` for the mesh builder, and
//! `rosebed-world`/`rosebed-worldgen` for the world and biome queries.

pub mod anaglyph;
pub mod lightning;
pub mod weather;
