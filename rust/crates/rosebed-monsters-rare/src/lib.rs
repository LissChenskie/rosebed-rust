//! Rust port of rosebed's rarer monsters: Ghast, Giant, PigZombie, Slime,
//! Squid and Wolf.
//!
//! The Zig originals live in `src/game/entity/`. Several modules they import
//! are still being ported in parallel, so this crate carries minimal local
//! stand-ins under [`shim`]; every one is marked `PORT-STUB:` and mirrors
//! only the surface these six files (and their carried-over tests) reach.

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
