//! Rust port of rosebed's block random-tick behavior:
//! `src/world/random_tick.zig` and `src/world/farming.zig`.
//!
//! Both ported modules import pieces of the world that are not ported yet.
//! Those live under [`shims`] as minimal local stand-ins extracted from the
//! Zig originals; every reduced spot is marked `PORT-STUB:`.

pub mod farming;
pub mod random_tick;
pub mod shims;
