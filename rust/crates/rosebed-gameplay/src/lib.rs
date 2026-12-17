//! Rust port of rosebed's `src/game/explosion.zig` and `src/game/interact.zig`.
//!
//! Both modules depend on game subsystems that are ported as separate crates
//! but are not directly usable here yet (World, Entities, entity kinds,
//! Player, raycast, Level, stats, ...). The private [`shim`] module holds the
//! minimal `PORT-STUB` extractions of those interfaces, each covering exactly
//! what the two ported files use; its `assets` module is an adapter over the
//! generated `rosebed-assets` registry.

pub mod explosion;
pub mod interact;

mod shim;
