//! Thin adapter onto the real `rosebed-game-physics` port.
//!
//! Every query the monster files reach (`ground_friction`, `walk_acceleration`,
//! `is_box_obstructed`, `is_any_liquid`, `is_in_lava`,
//! `is_bounding_box_burning` and `is_inside_water`) is exported from
//! `rosebed_game_physics::physics`, which is the port of
//! `src/game/physics.zig` and already speaks `rosebed-world::World`. Nothing
//! local remains here.

pub use rosebed_game_physics::physics::{
    ground_friction, is_any_liquid, is_bounding_box_burning, is_box_obstructed, is_in_lava,
    is_inside_water, walk_acceleration,
};
