//! `src/game/physics.zig` is the real `rosebed-game-physics` port.
//!
//! The ported functions take the real `rosebed-world::World`,
//! `rosebed-block::Block` and `rosebed-core` math types, which is exactly what
//! [`crate::shim::world`] now exposes.

pub use rosebed_game_physics::physics::*;
