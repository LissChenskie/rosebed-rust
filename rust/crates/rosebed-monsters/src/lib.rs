//! Rust port of rosebed's hostile mobs:
//! `src/game/entity/Creeper.zig`, `Skeleton.zig`, `Spider.zig` and `Zombie.zig`.
//!
//! The shared pieces now come from the real workspace crates where they can:
//! `rosebed-world` (with `rosebed-block`, `rosebed-chunk` and `rosebed-light`)
//! for the world, `rosebed-entity` for `Entity`, `rosebed-entity-nbt` for the
//! stored records, `rosebed-net` for watched metadata, the generated
//! `rosebed-assets` registry for sounds, `rosebed-item` (through
//! `rosebed-world`'s stack shim) for drops, `rosebed-pathfinder` for pathing,
//! `rosebed-player` for the player and `rosebed-game-physics` for collision
//! and raycast queries. The remaining modules under [`shims`] are adapters or
//! stand-ins for ports that are tied to their own internal shim stacks; every
//! reduced spot is marked `PORT-STUB:` with the reason.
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
