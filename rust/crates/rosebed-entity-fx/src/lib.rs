//! Rust port of rosebed's entity effects.
//!
//! This crate ports `src/game/entity/Particle.zig`, `PickupFx.zig` and
//! `FishHook.zig`. Dependencies that have not been ported yet are replaced by
//! the minimal local stand-ins in [`shims`], each marked `PORT-STUB:`.

pub mod fish_hook;
pub mod particle;
pub mod pickup_fx;
pub mod shims;
