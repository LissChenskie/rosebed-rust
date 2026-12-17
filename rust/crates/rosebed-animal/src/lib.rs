//! Rust port of rosebed's base Animal entity.
//!
//! The crate is built on the real workspace ports (`rosebed-assets`,
//! `rosebed-block`, `rosebed-chunk`, `rosebed-world`, `rosebed-entity`,
//! `rosebed-game-physics`, `rosebed-pathfinder`, `rosebed-mobs`). The few
//! remaining local adapters in [`animal`] are marked `PORT-STUB` with the exact
//! reason they are kept.

pub mod assets;
pub mod animal;
