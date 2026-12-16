//! PORT-STUB: stands in for the `Furnace` tile entity in
//! `src/world/furnace.zig`.
//!
//! The furnace screen reads the three slots and the two progress values;
//! smelting, ticking and NBT are not needed here.

use crate::shim::world::Stack;

pub const ID_KEY: &str = "Furnace";
pub const COOK_TICKS: i16 = 200;
pub const STACK_LIMIT: u8 = 64;
pub const SLOT_COUNT: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub burn_time: i16,
    pub item_burn_time: i16,
    pub cook_time: i16,
}

impl Furnace {
    pub fn is_burning(self) -> bool {
        self.burn_time > 0
    }

    pub fn cook_progress_scaled(self, span: i32) -> i32 {
        (self.cook_time as i32 * span) / COOK_TICKS as i32
    }

    pub fn burn_time_remaining_scaled(&mut self, span: i32) -> i32 {
        if self.item_burn_time == 0 {
            self.item_burn_time = COOK_TICKS;
        }
        (self.burn_time as i32 * span) / self.item_burn_time as i32
    }

    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        match index {
            0 => &mut self.input,
            1 => &mut self.fuel,
            _ => &mut self.output,
        }
    }
}
