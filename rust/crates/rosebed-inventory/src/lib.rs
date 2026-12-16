//! Rust port of rosebed's inventory and crafting.
//!
//! `inventory.rs` mirrors `src/game/Inventory.zig` and `crafting.rs` mirrors
//! `src/game/crafting.zig`; both keep the Zig module's public names where Rust
//! allows them so the two can be read side by side.

pub mod inventory;
pub mod crafting;
