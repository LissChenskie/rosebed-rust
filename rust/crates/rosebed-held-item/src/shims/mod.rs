//! Local `PORT-STUB` extractions of the not-yet-ported modules the three
//! ported render files depend on.
//!
//! Each module is documented with the real Zig file it stands in for and the
//! exact surface extracted. They are deliberately minimal: when the real
//! ports land these modules get deleted and the imports point at the real
//! crates.

pub mod atlas;
pub mod block;
pub mod chunk_mesher;
pub mod colorizer;
pub mod font;
pub mod game;
pub mod item;
pub mod light;
pub mod mob_model;
pub mod sign;
pub mod world;
