//! Rust port of rosebed's mob registry and spawners.
//!
//! This crate ports `src/game/mob.zig`, `src/game/mob_spawner.zig` and
//! `src/game/spawner.zig`. Those files lean on large parts of the game, so
//! [`shim`] adapts them to the workspace ports:
//!
//! - Real crates: `rosebed-entity`, `rosebed-net`, `rosebed-entity-fx`,
//!   `rosebed-player`, `rosebed-game-physics`, `rosebed-pathfinder`, and
//!   `rosebed-world` with `rosebed-block`, `rosebed-chunk`, `rosebed-light`
//!   and `rosebed-worldgen`.
//! - Still local with a `// PORT-STUB:` reason: `animal`, `entities` and
//!   `mobs`. `rosebed-animal`, `rosebed-animals`, `rosebed-monsters-rare` and
//!   `rosebed-entities` all depend on `rosebed-mobs`, so adopting them here
//!   would be a dependency cycle; `rosebed-monsters` is not cyclic but is
//!   built on its own animal/`Type` model, so it cannot fill this registry.

pub mod mob;
pub mod mob_spawner;
pub mod spawner;

pub mod world_mob_spawner;

pub mod shim;
