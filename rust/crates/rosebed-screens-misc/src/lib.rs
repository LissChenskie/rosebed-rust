//! Rust port of four miscellaneous rosebed GUI screens.
//!
//! One module per Zig file: `controls`, `stats`, `texture_packs` and `title`.
//! The screens are wired to the workspace ports of their dependencies; the few
//! remaining adapters are marked `PORT-STUB:` with the reason.

pub mod controls;
pub mod stats;
pub mod texture_packs;
pub mod title;

mod shims;
