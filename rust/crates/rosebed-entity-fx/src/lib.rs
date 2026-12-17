//! Rust port of rosebed's entity effects.
//!
//! This crate ports `src/game/entity/Particle.zig`, `PickupFx.zig` and
//! `FishHook.zig` on top of the real `rosebed-entity`, `rosebed-game-physics`,
//! `rosebed-world`, `rosebed-block`, `rosebed-chunk`, `rosebed-player`,
//! `rosebed-inventory`, `rosebed-item` and `rosebed-assets` ports. The few
//! remaining local stand-ins in [`shims`] are marked `PORT-STUB:`.

pub mod fish_hook;
pub mod particle;
pub mod pickup_fx;
pub mod shims;

#[cfg(test)]
mod test_support;
