//! PORT-STUB: minimal stand-in for `src/world/item.zig`.
//!
//! Only the item ids the monster drop tables name, plus the small
//! `Id`/`Stack` pair the world adapter passes around. `rosebed-block` has an
//! `item` module, but it is itself a reduced stub of the item registry (it
//! only names the items `block.zig` needs), so there is no real item port to
//! consolidate onto yet.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Arrow,
    Bone,
    Feather,
    Gunpowder,
    Record13,
    RecordCat,
    String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(rosebed_block::block::Block),
    Item(Item),
}

impl Id {
    /// The Zig tests read `stack.id.item`; this keeps that field-access
    /// behavior, trapping on a block id exactly like the untagged union.
    pub fn item(self) -> Item {
        match self {
            Id::Item(item) => item,
            Id::Block(block) => panic!("expected an item id, found block {block:?}"),
        }
    }
}
