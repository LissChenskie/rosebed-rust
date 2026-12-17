//! The world-facing modules `random_tick.zig` and `farming.zig` import.
//!
//! `block`, `chunk` and `light` are thin adapters over the real workspace crates
//! (`rosebed-block`, `rosebed-chunk`, `rosebed-light`). `world`, `block_update`,
//! `decorate` and `testing` are kept as local stand-ins because the
//! corresponding workspace crates are still bound to their own shim worlds or
//! expose no shared trait this crate could implement. Each reduction is marked
//! `PORT-STUB:` with its reason.

pub mod block;
pub mod block_update;
pub mod chunk;
pub mod decorate;
pub mod light;
pub mod testing;
pub mod world;
