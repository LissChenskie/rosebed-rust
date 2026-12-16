//! Rust port of rosebed's render atlas.
//!
//! `src/render/Atlas.zig` packs a 16x16 grid of 16x16 tiles into one OpenGL
//! texture, keeps track of which tiles are free and generates the CPU-side mip
//! chain. The GL entry points and the SDL PNG decoding it calls are external
//! dependencies that are not ported yet, so [`atlas`] carries the smallest
//! local shims for exactly what it uses, marked `PORT-STUB:`.

pub mod atlas;
