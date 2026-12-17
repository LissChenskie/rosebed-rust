//! Adapters over the real workspace ports, plus the few stand-ins that the
//! dependency crates cannot host.
//!
//! Fully backed by real crates:
//! - [`world`] re-exports `rosebed-world`, `rosebed-block`, `rosebed-chunk`,
//!   `rosebed-core`, `rosebed-entity-nbt`, `rosebed-light` and
//!   `rosebed-pathfinder`; its `testing` builders are `rosebed-chunk-view`'s
//!   port of `src/world/testing.zig`.
//! - [`animal`] re-exports `rosebed-animal`.
//! - [`physics`]/[`raycast`] re-export `rosebed-game-physics`.
//! - [`player`] re-exports `rosebed-player`.
//! - [`sheep`] re-exports `rosebed-animals`.
//! - [`monster`] re-exports `rosebed-monster` and bridges only
//!   `deliver_attack` to the local entity list.
//! - [`assets`] adapts the generated `rosebed-assets` registry to
//!   `rosebed-world`'s key-only sound type.
//!
//! Still local (each documents its `PORT-STUB:` reason): [`entities`],
//! [`gpa`], [`mob`] and [`zombie`].

pub mod assets;
pub mod animal;
pub mod entities;
pub mod gpa;
pub mod mob;
pub mod monster;
pub mod physics;
pub mod player;
pub mod raycast;
pub mod sheep;
pub mod world;
pub mod zombie;

pub use gpa::Gpa;

pub type AnyError = Box<dyn std::error::Error + Send + Sync + 'static>;
pub type AnyResult<T> = Result<T, AnyError>;
