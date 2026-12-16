//! Local shims for the parts of `world` the container screens import.

pub mod block;
pub mod chest;
pub mod dispenser;
pub mod furnace;
pub mod item;

pub use block::{Block, Id, Stack};
pub use item::Item;
