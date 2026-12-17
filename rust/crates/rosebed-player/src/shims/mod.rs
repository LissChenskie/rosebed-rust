//! Local adapters for the parts of `src/game/Player.zig`'s import graph that
//! cannot be served directly by the ported crates yet.
//!
//! Consolidated onto real crates and no longer here: `block`
//! (`rosebed-block`), `item`/`inventory` (`rosebed-item`/`rosebed-inventory`),
//! the `entity` data model, helpers and world-bound methods (`rosebed-entity`),
//! `physics`/`raycast` (`rosebed-game-physics`), `world` (`rosebed-world`,
//! with the `flatWorld` fixture from `rosebed-chunk-view::testing`), `fluid`
//! (`rosebed-fluid`), `Dimension` (`rosebed-core`'s canonical enum) and the
//! `achievements` ids (`rosebed-achievements`).
//!
//! Each module kept below documents what it re-exports and, where a
//! `PORT-STUB:` marker remains, the exact reason it cannot be dropped yet.

pub mod achievements;
pub mod assets;
pub mod block_update;
pub mod physics;
pub mod raycast;
pub mod world;
