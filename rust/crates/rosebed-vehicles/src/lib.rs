//! Rust port of rosebed's rideable vehicles: `src/game/entity/Boat.zig` and
//! `src/game/entity/Minecart.zig`.
//!
//! The vehicle logic is ported whole; the not-yet-ported dependencies
//! (`Entity`, `physics`, `world`, `block`, `item`, `Player`, `entity_nbt`)
//! are reduced to the smallest local stand-ins in [`shim`], each marked
//! `// PORT-STUB:`.

pub mod boat;
pub mod minecart;

pub mod shim;
