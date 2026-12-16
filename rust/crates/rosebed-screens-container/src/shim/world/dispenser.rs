//! PORT-STUB: stands in for the `Dispenser` tile entity in
//! `src/world/dispenser.zig`.
//!
//! The container screen only reads and writes the item array; the random
//! dispense and NBT logic is not needed here.

use crate::shim::world::Stack;

pub const ID_KEY: &str = "Trap";
pub const STACK_LIMIT: u8 = 64;
pub const SLOT_COUNT: usize = 9;
pub const ROWS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispenser {
    pub items: [Option<Stack>; SLOT_COUNT],
}

impl Default for Dispenser {
    fn default() -> Self {
        Dispenser {
            items: [None; SLOT_COUNT],
        }
    }
}

impl Dispenser {
    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(|maybe_stack| maybe_stack.is_none())
    }
}
