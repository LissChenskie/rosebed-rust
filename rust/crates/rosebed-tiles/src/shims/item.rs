//! PORT-STUB: stands in for `src/world/item.zig`.
//!
//! `Item` is a `u16` newtype for the same reason the Zig type is an
//! `enum(u16)` with a `_` fallback: any backing id is valid. Only the items the
//! tile modules name are declared, with their real ids from `item.zig`.

#![allow(non_upper_case_globals)]

pub const dye_meta_cactus: u16 = 2;
pub const coal_meta_charcoal: u16 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Item(pub u16);

impl Item {
    pub const pickaxe_iron: Item = Item(257);
    pub const arrow: Item = Item(262);
    pub const coal: Item = Item(263);
    pub const diamond: Item = Item(264);
    pub const ingot_iron: Item = Item(265);
    pub const ingot_gold: Item = Item(266);
    pub const stick: Item = Item(280);
    pub const pork_raw: Item = Item(319);
    pub const pork_cooked: Item = Item(320);
    pub const brick: Item = Item(336);
    pub const clay_ball: Item = Item(337);
    pub const fish_raw: Item = Item(349);
    pub const fish_cooked: Item = Item(350);
    pub const dye: Item = Item(351);
    pub const record_13: Item = Item(2256);
    pub const record_cat: Item = Item(2257);

    pub fn from_u16(value: u16) -> Item {
        Item(value)
    }

    pub fn numeric(self) -> u16 {
        self.0
    }

    /// PORT-STUB: `item.zig`'s `vanillaMaxStackSize` is a long table; only the
    /// declared ids are classified here (tools and records stack to one,
    /// everything else to 64).
    pub fn max_stack_size(self) -> u8 {
        if self == Item::pickaxe_iron || self == Item::record_13 || self == Item::record_cat {
            return 1;
        }
        64
    }
}
