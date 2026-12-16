// PORT-STUB: `src/world/item.zig` - only `Item.iconTile`, which
// `Particle.spawnItemPoof` calls. The item registry is not ported yet, so no
// icon is known and the caller falls back to tile 0.
#![allow(dead_code)]

/// PORT-STUB: `world.item.Item`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item;

impl Item {
    /// PORT-STUB: `Item.iconTile`.
    pub fn icon_tile(self, _damage: u16) -> Option<u8> {
        None
    }
}
