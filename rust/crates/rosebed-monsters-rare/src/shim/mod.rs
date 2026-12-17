//! Adapters over the real workspace ports, plus the few stand-ins that the
//! dependency crates cannot host.
//!
//! Fully backed by real crates:
//! - [`world`] re-exports `rosebed-world`, `rosebed-block`, `rosebed-chunk`,
//!   `rosebed-core` and `rosebed-entity-nbt`.
//! - [`animal`] re-exports `rosebed-animal`.
//! - [`physics`]/[`raycast`] re-export `rosebed-game-physics`.
//! - [`assets`] adapts the generated `rosebed-assets` registry to
//!   `rosebed-world`'s key-only sound type.
//!
//! Still local (each documents its `PORT-STUB:` reason): [`entities`],
//! [`gpa`], [`mob`], [`monster`], [`player`], [`sheep`] and [`zombie`].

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
