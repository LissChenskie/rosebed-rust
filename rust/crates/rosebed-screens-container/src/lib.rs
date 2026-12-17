//! Rust port of rosebed's container screens.
//!
//! Six files from `src/render/screen/`: the shared `container` drawing and
//! hit-testing helpers plus the chest, crafting, dispenser, furnace and
//! inventory screens, wired to the workspace ports of their dependencies:
//! `rosebed-gui`, `rosebed-render-core` (mesh builder and item lighting),
//! `rosebed-atlas`, `rosebed-font`, `rosebed-gl`, `rosebed-mob-model`,
//! `rosebed-inventory` (inventory, crafting and armor), `rosebed-item`,
//! `rosebed-tiles` (chest, dispenser, furnace) and `rosebed-window`. The
//! remaining adapters are marked `PORT-STUB:` with the reason.

pub mod chest;
pub mod container;
pub mod crafting;
pub mod dispenser;
pub mod furnace;
pub mod inventory;
pub mod stacks;

#[cfg(test)]
mod gui_tests;
