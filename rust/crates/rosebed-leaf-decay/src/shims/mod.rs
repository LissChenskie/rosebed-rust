//! Minimal local stand-ins for the not-yet-ported modules that
//! `leaf_decay.zig` imports.
//!
//! Each module here covers exactly what the ported file (and its carried-over
//! tests) reach, extracted from the Zig original. Reductions are marked
//! `PORT-STUB:`.

pub mod block;
pub mod chunk;
pub mod world;
