//! Rust port of rosebed's mob registry and spawners.
//!
//! This crate ports `src/game/mob.zig`, `src/game/mob_spawner.zig` and
//! `src/game/spawner.zig`. Those files lean on large parts of the game that
//! are being ported elsewhere in parallel (`Entities`, `entity/Animal`, every
//! mob type, `World`, `block`, ...), so the smallest local stand-ins live in
//! [`shim`], each marked `// PORT-STUB:`.

pub mod mob;
pub mod mob_spawner;
pub mod spawner;

pub mod world_mob_spawner;

pub mod shim;
