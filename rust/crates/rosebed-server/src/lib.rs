//! Rust port of rosebed's dedicated server session layer.
//!
//! Mirrors `src/server/Session.zig`: the per-connection state machine, player
//! management, entity tracking and packet handling. The game and world layers
//! it talks to are not ported yet, so `shims` provides the smallest faithful
//! local stand-ins for exactly the API surface the session uses.

pub mod session;
pub mod shims;
