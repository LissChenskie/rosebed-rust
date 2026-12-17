//! Port of `src/world/tile.zig`: helpers shared by every tile entity's NBT
//! representation.
//!
//! The allocator parameter of the Zig functions is dropped: Rust's containers
//! own their allocations, so the operations are infallible here.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

use rosebed_item::item::Item;
use crate::shims::block::{Block, Id, Stack};

/// Writes the `id`/`x`/`y`/`z` header every tile entity shares.
pub fn header(compound: &mut Compound, id_key: &[u8], pos: BlockPos) {
    nbt::put_duped(compound, b"id", Tag::String(id_key.to_vec()));
    nbt::put_duped(compound, b"x", Tag::Int(pos.x));
    nbt::put_duped(compound, b"y", Tag::Int(pos.y));
    nbt::put_duped(compound, b"z", Tag::Int(pos.z));
}

pub fn is_kind(compound: &Compound, id_key: &[u8]) -> bool {
    match compound.get(b"id".as_slice()) {
        Some(Tag::String(value)) => value.as_slice() == id_key,
        _ => false,
    }
}

pub fn position(compound: &Compound) -> Option<BlockPos> {
    Some(BlockPos::new(
        nbt::int_field(compound, b"x")?,
        nbt::int_field(compound, b"y")?,
        nbt::int_field(compound, b"z")?,
    ))
}

fn stored_id(stack: Stack) -> i16 {
    match stack.id {
        Id::Block(id) => id.id() as i16,
        Id::Item(id) => id.raw() as i16,
    }
}

fn store_stack(index: u8, stack: Stack) -> Tag {
    let mut compound = Compound::new();

    nbt::put_duped(&mut compound, b"Slot", Tag::Byte(index as i8));
    nbt::put_duped(&mut compound, b"id", Tag::Short(stored_id(stack)));
    nbt::put_duped(&mut compound, b"Count", Tag::Byte(stack.count as i8));
    nbt::put_duped(&mut compound, b"Damage", Tag::Short(stack.meta as i16));

    Tag::Compound(compound)
}

pub fn store_items(compound: &mut Compound, slots: &[Option<Stack>]) {
    let mut items: Vec<Tag> = Vec::new();
    for (index, maybe_stack) in slots.iter().enumerate() {
        let Some(stack) = maybe_stack else {
            continue;
        };
        items.push(store_stack(index as u8, *stack));
    }

    nbt::put_duped(
        compound,
        b"Items",
        Tag::List(List {
            element_type: TagId::Compound,
            items,
        }),
    );
}

fn load_stack(compound: &Compound) -> Option<Stack> {
    let raw = nbt::short_field(compound, b"id") as u16;
    let count = match compound.get(b"Count".as_slice()) {
        Some(Tag::Byte(value)) => *value as u8,
        _ => return None,
    };
    if count == 0 {
        return None;
    }

    let id = if raw < 256 {
        Id::Block(Block::from_id(raw as u8))
    } else {
        Id::Item(Item::from_raw(raw))
    };
    Some(Stack {
        id,
        count,
        meta: nbt::short_field(compound, b"Damage") as u16,
    })
}

pub fn load_items(compound: &Compound, slots: &mut [Option<Stack>]) {
    let Some(Tag::List(list)) = compound.get(b"Items".as_slice()) else {
        return;
    };
    for entry in &list.items {
        let Tag::Compound(slot_compound) = entry else {
            continue;
        };
        let index = match slot_compound.get(b"Slot".as_slice()) {
            Some(Tag::Byte(value)) => *value as u8,
            _ => continue,
        };
        if index as usize >= slots.len() {
            continue;
        }
        slots[index as usize] = load_stack(slot_compound);
    }
}
