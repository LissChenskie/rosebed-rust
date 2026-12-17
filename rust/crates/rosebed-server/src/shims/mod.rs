//! Adapters between `Session.zig` and the ported workspace crates.
//!
//! Most of the original shims are gone: the session now uses the real
//! `rosebed-block`, `rosebed-item`, `rosebed-chunk`, `rosebed-inventory`,
//! `rosebed-map`, `rosebed-tiles`, `rosebed-stats`, `rosebed-commands`,
//! `rosebed-entity`, `rosebed-player`, `rosebed-mobs` and `rosebed-world`
//! types directly, re-exported through [`world`] and [`game`] under the names
//! the Zig port used.
//!
//! What remains is integration glue that cannot name a single real type:
//!
//! - [`game::Level`] ties a world, a player roster and an entity list together;
//!   no real crate composes all three with the server's value-based entities.
//! - [`game::Entities`] and the per-entity records are kept because the real
//!   `rosebed-entities` port is typed over its own heap-pinned shim family, not
//!   against this server's value-based mobs.
//! - [`world::World`] derefs to the real `rosebed-world` world and only keeps
//!   the tile-entity stores: `rosebed-world`'s tiles carry its own `Stack`
//!   type, while the inventory/player side (and the window slot table that
//!   mixes both) uses `rosebed-inventory`'s, and the real sign/note records
//!   live in `rosebed-tiles`.
//! - The world-coupled helpers (`tnt`, `block_update`, `portal`, `farming`,
//!   `jukebox`, `note` triggers) stay local because each real port takes its
//!   own concrete `World` shim; `redstone` reuses the real engine by moving
//!   this world into its wrapper for the call.
//!
//! Every kept shim carries a `PORT-STUB:` comment with the exact reason.

pub mod game;
pub mod world;
