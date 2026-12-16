//! Minimal local stand-ins for the not-yet-ported modules that
//! `random_tick.zig` and `farming.zig` import.
//!
//! Each module here covers exactly what the two ported files (and their
//! carried-over tests) reach, extracted from the Zig original. Reductions are
//! marked `PORT-STUB:`.

pub mod block;
pub mod block_update;
pub mod chunk;
pub mod decorate;
pub mod light;
pub mod testing;
pub mod world;
