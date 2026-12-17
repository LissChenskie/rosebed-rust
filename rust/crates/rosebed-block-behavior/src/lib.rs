//! Rust port of rosebed's block random-tick behavior:
//! `src/world/random_tick.zig` and `src/world/farming.zig`.
//!
//! Both ported modules run against this crate's local `World` surface. The
//! leaf types are the real workspace crates (`rosebed-block` for the block
//! registry, `rosebed-chunk` for the chunk column, `rosebed-light` for the
//! lighting engine); the world seam and the modules still bound to their own
//! world shims live under [`shims`], with every reduced spot marked
//! `PORT-STUB:` and its reason documented.

pub mod farming;
pub mod random_tick;
pub mod shims;
