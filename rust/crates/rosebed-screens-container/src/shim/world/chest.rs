//! PORT-STUB: stands in for the `Chest` tile entity in `src/world/chest.zig`.
//!
//! The container screen only reads and writes the item array; NBT
//! save/load is not needed here.

use crate::shim::world::Stack;

pub const ID_KEY: &str = "Chest";
pub const STACK_LIMIT: u8 = 64;
pub const SLOT_COUNT: usize = 27;
pub const ROWS: u8 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chest {
    pub items: [Option<Stack>; SLOT_COUNT],
}

impl Default for Chest {
    fn default() -> Self {
        Chest {
            items: [None; SLOT_COUNT],
        }
    }
}

impl Chest {
    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(|maybe_stack| maybe_stack.is_none())
    }
}
