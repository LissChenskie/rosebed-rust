//! Adapter over the real `rosebed-player` port.
//!
//! `Player` and `Name` are `rosebed_player::player`. The mob shims only carry
//! pointers to live players (the `Tick` roster) and call the damage entry
//! points (`absorbs_hit`, `hurt_from`, `hurt_by_hostile`), so no part of the
//! player needs a local stand-in.

pub use rosebed_player::player::{Name, Player};

pub const max_name: usize = rosebed_player::player::MAX_NAME;
