//! Local shims for the parts of `game` the container screens import.

pub mod crafting;
pub mod inventory;
pub mod window;

pub use inventory::{Inventory, ItemStack};
pub use window::{Kind, Slot, Window};
