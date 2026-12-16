//! Local adapters for the parts of `src/game/Player.zig`'s import graph that
//! cannot be served directly by the ported crates yet.
//!
//! Consolidated onto real crates and no longer here: `block`
//! (`rosebed-block`), `item`/`inventory` (`rosebed-item`/`rosebed-inventory`),
//! the `entity` data model and helpers (`rosebed-entity`), `world`
//! (`rosebed-world`), `fluid` (`rosebed-fluid`) and the `achievements` ids
//! (`rosebed-achievements`).
//!
//! Each module kept below starts with a `PORT-STUB:` note naming the real
//! crate and the exact reason it cannot be dropped yet.

pub mod achievements;
pub mod assets;
pub mod block_update;
pub mod physics;
pub mod raycast;
pub mod world;
