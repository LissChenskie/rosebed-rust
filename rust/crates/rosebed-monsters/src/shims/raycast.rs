//! Thin adapter onto the real `rosebed-game-physics` raycast port.
//!
//! `rosebed_game_physics::raycast` is the port of `src/game/raycast.zig` and
//! casts against `rosebed-world::World`, so the monster code can call it
//! directly. [`Hit`] carries the real face and distance alongside the block
//! position.

pub use rosebed_game_physics::raycast::{Hit, cast, cast_blocks, cast_collision, cast_with};
