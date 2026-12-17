//! Adapter onto the real `rosebed-game-physics` port.
//!
//! The obstructed/liquid box queries live in `rosebed_game_physics::physics`;
//! nothing is shimmed here any more. Both take the consolidated
//! `rosebed-world::World` (the same `World` this crate's adapter re-exports).

pub use rosebed_game_physics::physics::{is_any_liquid, is_box_obstructed};
