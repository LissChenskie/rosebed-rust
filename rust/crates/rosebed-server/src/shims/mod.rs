//! Adapters between `Session.zig` and the ported workspace crates.
//!
//! Most of the original shims are gone: the session now uses the real
//! `rosebed-block`, `rosebed-item`, `rosebed-chunk`, `rosebed-inventory`,
//! `rosebed-map`, `rosebed-tiles`, `rosebed-stats`, `rosebed-commands` and
//! `rosebed-entity` types directly, re-exported through [`world`] and [`game`]
//! under the names the Zig port used.
//!
//! What remains is integration glue that cannot name a single real type:
//!
//! - [`game::Level`] ties a world, a player roster and an entity list together;
//!   no real crate composes all three.
//! - [`game::Player`], [`game::Entities`], [`game::mob`] and the per-entity
//!   records are kept because the real `rosebed-player`, `rosebed-entities`
//!   and `rosebed-mobs` ports are written against their own local `World`,
//!   `Animal` and player shims, not against this server's world.
//! - [`world::World`] keeps the server's tile-entity stores so that the window
//!   pointer model sees one `Stack` type. The real `rosebed-world` uses
//!   `rosebed-world`'s own `Stack`, while the inventory/player side uses
//!   `rosebed-inventory`'s; a window mixes both in one slot table.
//! - The world-coupled helpers (`tnt`, `block_update`, `portal`, `farming`,
//!   `jukebox`, `redstone`, `note` triggers) stay local because each real port
//!   takes its own concrete `World` shim.
//!
//! Every kept shim carries a `PORT-STUB:` comment with the exact reason.

pub mod game;
pub mod world;
