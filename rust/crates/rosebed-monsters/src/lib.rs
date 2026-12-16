//! Rust port of rosebed's hostile mobs:
//! `src/game/entity/Creeper.zig`, `Skeleton.zig`, `Spider.zig` and `Zombie.zig`.
//!
//! The mobs import pieces of the game that are not ported to Rust yet
//! (`Animal`, `Monster`, `mob`, `Entity`, the world, assets, explosion and the
//! entity list). Those live under [`shims`] as minimal local stand-ins
//! extracted from the Zig originals; every reduced spot is marked
//! `PORT-STUB:`.
//!
//! Ownership adaptations from Zig (also noted in each module):
//! - Zig's `@fieldParentPtr` recoveries of an owning mob from an embedded
//!   `Animal`/`Monster` have no safe Rust equivalent. Each mob therefore keeps
//!   its own `attack`/`attack_blocked`/`update_action_state` methods, and
//!   [`shims::monster::Monster::update_action_state`] takes them as closures.
//! - Allocator parameters disappear: Rust containers own their memory. This
//!   affects `deinit`, `spawn` and `store`/`load` signatures.

pub mod creeper;
pub mod shims;
pub mod skeleton;
pub mod spider;
pub mod zombie;
