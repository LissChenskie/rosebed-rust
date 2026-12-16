//! Rust port of four miscellaneous rosebed GUI screens.
//!
//! One module per Zig file: `controls`, `stats`, `texture_packs` and `title`.
//! The dependencies of those screens are not ported yet, so `shims` holds the
//! smallest local stand-ins for exactly what they use, each marked
//! `PORT-STUB:` where it stands in for the real thing.

pub mod controls;
pub mod stats;
pub mod texture_packs;
pub mod title;

mod shims;
