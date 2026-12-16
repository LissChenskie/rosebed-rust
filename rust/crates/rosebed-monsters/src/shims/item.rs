//! PORT-STUB: minimal stand-in for `src/world/item.zig`.
//!
//! Only the item ids the monster drop tables name.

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
