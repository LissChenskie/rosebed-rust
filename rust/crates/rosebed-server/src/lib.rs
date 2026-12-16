//! Rust port of rosebed's dedicated server session layer.
//!
//! Mirrors `src/server/Session.zig`: the per-connection state machine, player
//! management, entity tracking and packet handling. It is built on the ported
//! workspace crates, with `shims` adapting the integration points that no
//! single crate owns.

pub mod session;
pub mod shims;
