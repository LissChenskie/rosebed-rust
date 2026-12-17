//! Rust port of rosebed's rarer monsters: Ghast, Giant, PigZombie, Slime,
//! Squid and Wolf.
//!
//! The Zig originals live in `src/game/entity/`. The crate now runs on the real
//! workspace ports where they exist - `rosebed-animal` for the animal base,
//! `rosebed-world` (with `rosebed-block`, `rosebed-chunk`, `rosebed-light`),
//! `rosebed-entity`, `rosebed-entity-nbt`, `rosebed-entity-fx`,
//! `rosebed-game-physics`, `rosebed-pathfinder`, `rosebed-mobs`,
//! `rosebed-monster`, `rosebed-player`, `rosebed-animals` and
//! `rosebed-projectiles`. [`shim`] keeps only the adapters and stand-ins that
//! the dependency crates cannot host, each marked `PORT-STUB:` with the exact
//! reason.

#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_assignments)]
#![allow(unused_mut)]

pub mod shim;

pub mod ghast;
pub mod giant;
pub mod pig_zombie;
pub mod slime;
pub mod squid;
pub mod wolf;
