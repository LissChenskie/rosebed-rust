//! `src/game/physics.zig` is `rosebed-game-physics::physics`.
//!
//! The real port now takes `rosebed-world`'s `World` and `rosebed-block`'s
//! `Block`, the same types this crate uses, so everything is re-exported
//! directly instead of being copied here.

pub use rosebed_game_physics::physics::*;
