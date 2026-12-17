//! `src/game/raycast.zig` is `rosebed-game-physics::raycast`.
//!
//! The real port now takes `rosebed-world`'s `World` and `rosebed-block`'s
//! `Block`, the same types this crate uses, so `cast` is re-exported directly.
//! `Player.zig` only calls `raycast.cast` (from `thirdPersonDistance`).

pub use rosebed_game_physics::raycast::*;
