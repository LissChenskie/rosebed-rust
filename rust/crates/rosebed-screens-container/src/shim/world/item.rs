//! PORT-STUB: stands in for `src/world/item.zig`.
//!
//! Only the armor types the inventory screen names are extracted: the armor
//! slot/material enums with their real reduction and durability formulas, and
//! an `Item` newtype whose `armor()` has no item table behind it yet.

#![allow(non_upper_case_globals)]

use crate::shim::world::block::Stack;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Item(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArmorSlot {
    Helmet,
    Chestplate,
    Leggings,
    Boots,
}

impl ArmorSlot {
    pub fn from_backing_int(value: usize) -> ArmorSlot {
        match value {
            0 => ArmorSlot::Helmet,
            1 => ArmorSlot::Chestplate,
            2 => ArmorSlot::Leggings,
            _ => ArmorSlot::Boots,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArmorMaterial {
    Leather,
    Chain,
    Iron,
    Diamond,
    Gold,
}

impl ArmorMaterial {
    pub fn level(self) -> u8 {
        match self {
            ArmorMaterial::Leather => 0,
            ArmorMaterial::Chain | ArmorMaterial::Gold => 1,
            ArmorMaterial::Iron => 2,
            ArmorMaterial::Diamond => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Armor {
    pub slot: ArmorSlot,
    pub material: ArmorMaterial,
}

impl Armor {
    pub fn damage_reduction(self) -> i32 {
        match self.slot {
            ArmorSlot::Helmet => 3,
            ArmorSlot::Chestplate => 8,
            ArmorSlot::Leggings => 6,
            ArmorSlot::Boots => 3,
        }
    }

    pub fn max_damage(self) -> u16 {
        let base: u16 = match self.slot {
            ArmorSlot::Helmet => 11,
            ArmorSlot::Chestplate => 16,
            ArmorSlot::Leggings => 15,
            ArmorSlot::Boots => 13,
        };
        (base * 3) << self.material.level()
    }
}

impl Item {
    pub fn armor(self) -> Option<Armor> {
        // PORT-STUB: the item definition table (which ids are armor) is not
        // ported here.
        None
    }

    pub fn max_damage(self) -> u16 {
        if let Some(armor) = self.armor() {
            return armor.max_damage();
        }
        // PORT-STUB: tool durability lives in the item table.
        0
    }

    pub fn display_name(self, _meta: u16) -> &'static str {
        // PORT-STUB: item names live in the not-yet-ported item.zig.
        ""
    }
}

impl Stack {
    /// Mirrors `Inventory.fitsArmorSlot`'s item half: an armor item only fits
    /// its own slot.
    pub fn fits_armor_slot(self, slot: ArmorSlot) -> bool {
        match self.id {
            crate::shim::world::Id::Block(_) => false,
            crate::shim::world::Id::Item(id) => match id.armor() {
                Some(armor) => armor.slot == slot,
                None => false,
            },
        }
    }
}
