//! Thin adapters that cannot be replaced by a real workspace crate.
//!
//! Everything else that used to live here now comes straight from
//! `rosebed-entity`, `rosebed-game-physics`, `rosebed-world`,
//! `rosebed-block`, `rosebed-chunk`, `rosebed-player`, `rosebed-inventory`
//! and `rosebed-item`. [`assets`] is a thin adapter over the generated
//! `rosebed-assets` registry: it keeps the crate's `sounds::...` paths and
//! converts to the key-only `Sound` handle `World::play_sound_effect` takes.

pub mod assets;
pub mod item_entity;
