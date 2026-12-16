// PORT-STUB: minimal stand-in for `src/world/item.zig` and `world.Stack`.
//!
//! Only the item ids, armour properties and stack behavior Player.zig reaches
//! (through `Inventory`) are extracted. Damage and protection numbers are the
//! originals.

use super::block::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ArmorSlot {
    Helmet = 0,
    Chestplate = 1,
    Leggings = 2,
    Boots = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Item {
    HelmetIron = 306,
    ChestplateIron = 307,
    HelmetDiamond = 310,
    ChestplateDiamond = 311,
    LeggingsDiamond = 312,
    BootsDiamond = 313,
}

impl Item {
    pub fn armor(self) -> Option<Armor> {
        Some(match self {
            Item::HelmetIron => Armor {
                slot: ArmorSlot::Helmet,
                material: ArmorMaterial::Iron,
            },
            Item::ChestplateIron => Armor {
                slot: ArmorSlot::Chestplate,
                material: ArmorMaterial::Iron,
            },
            Item::HelmetDiamond => Armor {
                slot: ArmorSlot::Helmet,
                material: ArmorMaterial::Diamond,
            },
            Item::ChestplateDiamond => Armor {
                slot: ArmorSlot::Chestplate,
                material: ArmorMaterial::Diamond,
            },
            Item::LeggingsDiamond => Armor {
                slot: ArmorSlot::Leggings,
                material: ArmorMaterial::Diamond,
            },
            Item::BootsDiamond => Armor {
                slot: ArmorSlot::Boots,
                material: ArmorMaterial::Diamond,
            },
        })
    }

    pub fn max_damage(self) -> u16 {
        match self.armor() {
            Some(armor) => armor.max_damage(),
            None => 0,
        }
    }
}

/// Rust stand-in for `world.Id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
    Item(Item),
}

/// Rust stand-in for `world.Stack` (`Inventory.ItemStack`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn max_damage(&self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
    }

    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta = self.meta.wrapping_add(amount);
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}
