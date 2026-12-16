//! Rust port of rosebed's rideable vehicles: `src/game/entity/Boat.zig` and
//! `src/game/entity/Minecart.zig`.
//!
//! The vehicle logic is ported whole on top of the real workspace crates:
//! `rosebed-entity`, `rosebed-game-physics`, `rosebed-world`, `rosebed-block`,
//! `rosebed-chunk`, `rosebed-item`, `rosebed-entity-nbt` and `rosebed-player`.

pub mod boat;
pub mod minecart;

#[cfg(test)]
pub mod testing;
