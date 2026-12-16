// PORT-STUB: minimal stand-in for `src/game/Inventory.zig`.
//!
//! Player.zig only touches the armour array, `armorSlot`,
//! `totalArmorValue` and `damageArmor`; the stacking, save and hotbar machinery
//! is left to the real Inventory port.

use super::item::{ArmorSlot, Id, Stack};

pub const MAX_STACK_SIZE: u8 = 64;
pub const HOTBAR_SIZE: u8 = 9;
pub const SIZE: usize = 36;
pub const ARMOR_SIZE: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Inventory {
    pub slots: [Option<Stack>; SIZE],
    pub armor: [Option<Stack>; ARMOR_SIZE],
    pub selected: u8,
}

impl Default for Inventory {
    fn default() -> Inventory {
        Inventory {
            slots: std::array::from_fn(|_| None),
            armor: std::array::from_fn(|_| None),
            selected: 0,
        }
    }
}

impl Inventory {
    pub fn armor_slot(&mut self, slot: ArmorSlot) -> &mut Option<Stack> {
        &mut self.armor[slot as usize]
    }

    pub fn total_armor_value(&self) -> i32 {
        let mut protection: i32 = 0;
        let mut remaining: i32 = 0;
        let mut capacity: i32 = 0;

        for maybe_stack in &self.armor {
            let Some(stack) = maybe_stack else { continue };
            let piece = match stack.id {
                Id::Item(id) => match id.armor() {
                    Some(armor) => armor,
                    None => continue,
                },
                Id::Block(_) => continue,
            };
            let max: i32 = piece.max_damage() as i32;
            remaining += max - stack.meta as i32;
            capacity += max;
            protection += piece.damage_reduction();
        }

        if capacity == 0 {
            return 0;
        }
        (protection - 1) * remaining / capacity + 1
    }

    pub fn damage_armor(&mut self, amount: u16) {
        for slot in &mut self.armor {
            if let Some(stack) = slot {
                if !matches!(stack.id, Id::Item(id) if id.armor().is_some()) {
                    continue;
                }
                stack.damage(amount);
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }
}
