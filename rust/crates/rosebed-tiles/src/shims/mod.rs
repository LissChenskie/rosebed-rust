//! PORT-STUB: adapters and stand-ins for dependencies this crate cannot take
//! directly.
//!
//! [`block`] and [`item`] are thin adapters over the real `rosebed-block` and
//! `rosebed-item` ports (`Id`/`Stack` wrappers, and the Zig-style lowercase
//! metadata constant names). [`world`] and [`testing`] stand in for the real
//! `World` and flat test world, which cannot come from `rosebed-world`
//! because that crate depends on `rosebed-save`, which depends on this one:
//! depending back would be a cycle.

pub mod block;
pub mod item;
pub mod testing;
pub mod world;
