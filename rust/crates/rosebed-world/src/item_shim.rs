//! PORT-STUB: stands in for `src/world/item.zig`.
//!
//! `Item` is a `u16` newtype for the same reason the real Zig type is a
//! `u16` enum with a `_` fallback: any backing id is valid. Only the items
//! `World.zig` (and the tests carried over from it) name are declared, with
//! their real ids from `item.zig`.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Item(pub u16);

impl Item {
    pub const pickaxe_iron: Item = Item(257);
    pub const arrow: Item = Item(262);
    pub const coal: Item = Item(263);
    pub const diamond: Item = Item(264);
    pub const ingot_iron: Item = Item(265);
    pub const stick: Item = Item(280);
    pub const string: Item = Item(287);
    pub const seeds: Item = Item(295);
    pub const wheat: Item = Item(296);
    pub const flint: Item = Item(318);
    pub const pork_raw: Item = Item(319);
    pub const pork_cooked: Item = Item(320);
    pub const door_wood: Item = Item(324);
    pub const door_iron: Item = Item(330);
    pub const redstone: Item = Item(331);
    pub const snowball: Item = Item(332);
    pub const brick: Item = Item(336);
    pub const clay_ball: Item = Item(337);
    pub const reed: Item = Item(338);
    pub const egg: Item = Item(344);
    pub const glowstone_dust: Item = Item(348);
    pub const fish_raw: Item = Item(349);
    pub const fish_cooked: Item = Item(350);
    pub const dye: Item = Item(351);
    pub const bed: Item = Item(355);
    pub const repeater: Item = Item(356);
    pub const record_13: Item = Item(2256);
    pub const record_cat: Item = Item(2257);

    pub fn from_u16(value: u16) -> Item {
        Item(value)
    }

    pub fn numeric(self) -> u16 {
        self.0
    }

    pub fn max_stack_size(self) -> u8 {
        // PORT-STUB: the real item table has per-item limits (tools stack to
        // one, records to one); nothing in World.zig distinguishes them.
        64
    }

    pub fn max_damage(self) -> u16 {
        0
    }
}
