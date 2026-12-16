//! PORT-STUB: minimal stand-in for `src/game/Inventory.zig`'s `ItemStack`
//! (which is `world.Stack`).
//!
//! The stack icon renderer is stubbed out, so only the field shape survives.

use crate::shims::world::Id;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemStack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}
