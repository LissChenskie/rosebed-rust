//! PORT-STUB: stands in for `src/game/Inventory.zig`.
//!
//! The container screens only read the inventory's slot and armor arrays and
//! the `hotbar_size` / `armor_size` constants; the click, merge and save
//! logic is not needed here.

use crate::shim::world::Stack;

pub type ItemStack = Stack;

const SLOT_COUNT: usize = 36;
const ARMOR_COUNT: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; SLOT_COUNT],
    pub armor: [Option<ItemStack>; ARMOR_COUNT],
    pub selected: u8,
}

impl Inventory {
    pub const MAX_STACK_SIZE: u8 = 64;
    pub const HOTBAR_SIZE: usize = 9;
    pub const SIZE: usize = SLOT_COUNT;
    pub const ARMOR_SIZE: usize = ARMOR_COUNT;
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory {
            slots: [None; SLOT_COUNT],
            armor: [None; ARMOR_COUNT],
            selected: 0,
        }
    }
}
