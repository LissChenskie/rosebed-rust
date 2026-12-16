//! Rust port of rosebed's chunk mesher.
//!
//! [`chunk_mesher`] is the port of `src/render/chunk_mesher.zig`. [`shims`]
//! holds the minimal local stand-ins for the dependencies that are not ported
//! to Rust yet (the render-side atlas/colorizer/anaglyph helpers and the
//! `src/world/` pieces the mesher touches); every item there is marked with
//! `PORT-STUB`.

pub mod chunk_mesher;
pub mod shims;
