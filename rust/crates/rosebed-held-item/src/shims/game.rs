//! PORT-STUB: stands in for `src/game/Inventory.zig`'s item-stack alias.
//!
//! `Inventory.ItemStack` is `world.Stack` in the original; the shim keeps the
//! same alias so the ported code reads like the Zig.

pub mod inventory {
    pub type ItemStack = crate::shims::block::Stack;
}
