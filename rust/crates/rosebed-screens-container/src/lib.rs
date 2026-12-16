//! Rust port of rosebed's container screens.
//!
//! Six files from `src/render/screen/`: the shared `container` drawing and
//! hit-testing helpers plus the chest, crafting, dispenser, furnace and
//! inventory screens. The modules under [`shim`] are local stand-ins for the
//! not-yet-ported dependencies (`gui`, `MeshBuilder`, `Atlas`, `game`,
//! `world`, `mob_model`, `item_lighting`, `gl`); each one is marked
//! `PORT-STUB` with the real Zig file it stands in for.

pub mod chest;
pub mod container;
pub mod crafting;
pub mod dispenser;
pub mod furnace;
pub mod inventory;
pub mod shim;
