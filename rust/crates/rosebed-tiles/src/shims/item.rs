//! PORT-STUB: thin naming adapter over `rosebed-item`.
//!
//! `rosebed-item` is the real port of `item.zig`; this module re-exports it so
//! the tile modules, their carried-over tests and the crates that consume this
//! one keep referring to the same `Item` id space. It only adds the Zig-style
//! lowercase metadata constant names (`dye_meta_cactus`,
//! `coal_meta_charcoal`); the real crate spells them `DYE_META_CACTUS` and
//! `COAL_META_CHARCOAL`.

#![allow(non_upper_case_globals)]

pub use rosebed_item::item::*;

pub const dye_meta_cactus: u16 = rosebed_item::item::DYE_META_CACTUS;
pub const coal_meta_charcoal: u16 = rosebed_item::item::COAL_META_CHARCOAL;
