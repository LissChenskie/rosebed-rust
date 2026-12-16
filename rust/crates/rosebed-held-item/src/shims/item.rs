//! PORT-STUB: stands in for `src/world/item.zig`.
//!
//! Only the items the three ported render modules name are extracted, with
//! just enough of `iconTile` to answer for them. The full 300+ item table
//! stays in the real file.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Coal,
    FishingRod,
}

impl Item {
    pub fn icon_tile(self, damage: u16) -> Option<u8> {
        let _ = damage;
        match self {
            // `vanillaIcon`: `.coal => 7`.
            Item::Coal => Some(7),
            Item::FishingRod => None,
        }
    }
}
