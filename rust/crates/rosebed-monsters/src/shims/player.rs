//! Thin adapter onto the real `rosebed-player` port.
//!
//! `rosebed-player` is the port of `src/game/Player.zig`, built on
//! `rosebed-world::World` and `rosebed-entity::Entity`, so its `Player` is
//! re-exported directly. The old local `Player::new` constructor had no caller.

pub use rosebed_player::player::Player;
