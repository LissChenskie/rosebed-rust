//! Rust port of rosebed's passive animal mobs.
//!
//! This crate ports `src/game/entity/{Chicken,Cow,Pig,Sheep}.zig` one Rust
//! module at a time. The animal logic is built on the real workspace ports:
//! `rosebed-animal` for `Animal`, `rosebed-world`/`rosebed-chunk`/
//! `rosebed-block`/`rosebed-item`/`rosebed-entity-nbt` for the world types and
//! `rosebed-mobs` for the mob registry ids and metadata payloads. Sound
//! identities come from the generated `rosebed-assets` registry through the
//! thin adapter in [`shims::assets`]; the few remaining adapters in [`shims`]
//! are marked `PORT-STUB:` with the exact reason they are kept.

pub mod chicken;
pub mod cow;
pub mod pig;
pub mod sheep;
pub mod shims;
