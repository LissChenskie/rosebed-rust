//! Rust port of rosebed's render-side weather helpers.
//!
//! Three modules of `src/render/`: the lightning bolt mesh ([`lightning`]),
//! the rain and snow columns ([`weather`]) and the anaglyph stereo passes
//! ([`anaglyph`]). The not-yet-ported `world`, `MeshBuilder` and `gl`
//! dependencies sit behind the smallest local shims in [`shims`], each marked
//! `PORT-STUB:`.

pub mod anaglyph;
pub mod lightning;
pub mod shims;
pub mod weather;
