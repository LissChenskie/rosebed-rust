// PORT-STUB: subset of `src/game/Inventory.zig`, covering the slot layout and
// the operations `interact.zig` performs on it.
//!
//! `rosebed-inventory` is the full port, but it depends on `rosebed-save`,
//! which reaches `rosebed-world` -> `rosebed-light` -> `rosebed-terrain`, and
//! `rosebed-terrain` does not compile in this workspace yet; until that chain
//! is fixed this local subset is the only usable form.

use crate::shim::world::{Id, Stack};

pub type ItemStack = Stack;

pub const SIZE: usize = 36;
pub const ARMOR_SIZE: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; SIZE],
    pub armor: [Option<ItemStack>; ARMOR_SIZE],
    pub selected: u8,
}

impl Default for Inventory {
    fn default() -> Inventory {
        Inventory {
            slots: [None; SIZE],
            armor: [None; ARMOR_SIZE],
            selected: 0,
        }
    }
}

impl Inventory {
    pub fn selected_stack(&self) -> Option<ItemStack> {
        self.slots[self.selected as usize]
    }

    pub fn consume_item(&mut self, id: Id) -> bool {
        for slot in &mut self.slots {
            let Some(stack) = slot else { continue };
            if stack.id != id {
                continue;
            }

            if stack.count <= 1 {
                *slot = None;
            } else {
                slot.as_mut().unwrap().count = stack.count - 1;
            }
            return true;
        }
        false
    }
}
