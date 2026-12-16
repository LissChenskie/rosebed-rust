//! Port of `src/game/Inventory.zig`.
//!
//! `Inventory.zig` builds on `world.Stack` / `world.Id` from
//! `src/world/block.zig`, `world.item.ArmorSlot` from `src/world/item.zig`
//! and `world.save.InventoryEntry` from `src/world/save.zig`.
//!
//! The block and item registries are already ported as the separate
//! `rosebed-block` and `rosebed-item` crates, but the two do not know each
//! other: `rosebed-block`'s own `Id`/`Stack` are bound to its stub item
//! module. This file therefore mirrors `Id`/`Stack` on top of the real item
//! registry, and shims the save entry. Each shim is marked `PORT-STUB` and is
//! extracted from the real Zig source.

#![allow(non_upper_case_globals)]

pub use rosebed_block::block::Block;
pub use rosebed_item::item::{ArmorSlot, Item};

// ---------------------------------------------------------------------------
// PORT-STUB shims for the not-yet-ported parts of `src/world/`
// ---------------------------------------------------------------------------

/// PORT-STUB: `world.Id`, the `Id` union from `src/world/block.zig`
/// (`union(enum) { block: Block, item: Item }`), rebuilt over `rosebed-item`'s
/// real `Item` because the block crate's `Id` is tied to its item stub.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    /// `.{ .block = id }`.
    pub const fn block(id: Block) -> Id {
        Id::Block(id)
    }

    /// `.{ .item = id }`.
    pub const fn item(id: Item) -> Id {
        Id::Item(id)
    }

    /// `Id.eql` from `block.zig`.
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    /// `Id.numeric` from `block.zig`.
    pub fn numeric(self) -> i16 {
        match self {
            Id::Block(id) => id.id() as i16,
            Id::Item(id) => id.raw() as i16,
        }
    }

    /// `Id.fromNumeric` from `block.zig`.
    pub fn from_numeric(value: i16) -> Id {
        let raw = value as u16;
        if raw < 256 {
            Id::Block(Block::from_id(raw as u8))
        } else {
            Id::Item(Item::from_raw(raw))
        }
    }

    /// `Id.maxStackSize` from `block.zig`.
    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }

    /// `Id.key` from `block.zig`.
    pub fn key(self) -> &'static str {
        match self {
            Id::Block(id) => id.def().key,
            Id::Item(id) => id.def().key,
        }
    }

    /// `Id.isVanilla` from `block.zig`.
    pub fn is_vanilla(self) -> bool {
        match self {
            Id::Block(id) => id.is_vanilla(),
            Id::Item(id) => id.is_vanilla(),
        }
    }
}

/// PORT-STUB: `world.Stack` (`block.Stack` in `src/world/block.zig`), the
/// carried item stack. Only the fields and methods `Inventory.zig` uses are
/// ported (`displayName`, `blockMeta` and `isDamaged` have no caller here).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub const fn new(id: Id, count: u8) -> Stack {
        Stack { id, count, meta: 0 }
    }

    /// `Stack.maxDamage` from `block.zig`.
    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
    }

    /// `Stack.damage` from `block.zig`.
    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta += amount;
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}

pub type ItemStack = Stack;

/// PORT-STUB: `world.save.InventoryEntry` from `src/world/save.zig`
/// (`slot: u8, id: i16, count: u8, damage: i16 = 0, key: []const u8 = ""`).
/// `key` is `&'static str` because every key in the Rust registries is static.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct InventoryEntry {
    pub slot: u8,
    pub id: i16,
    pub count: u8,
    pub damage: i16,
    pub key: &'static str,
}

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

pub const max_stack_size: u8 = 64;
pub const hotbar_size: u8 = 9;
pub const size: usize = 36;
pub const armor_size: usize = 4;

#[derive(Clone)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; size],
    pub armor: [Option<ItemStack>; armor_size],
    pub selected: u8,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory {
            slots: [None; size],
            armor: [None; armor_size],
            selected: 0,
        }
    }
}

impl Inventory {
    pub fn selected_stack(&self) -> Option<ItemStack> {
        self.slots[self.selected as usize]
    }

    pub fn armor_slot(&mut self, slot: ArmorSlot) -> &mut Option<ItemStack> {
        &mut self.armor[slot as usize]
    }

    pub fn fits_armor_slot(stack: ItemStack, slot: ArmorSlot) -> bool {
        match stack.id {
            Id::Block(id) => id == Block::pumpkin && slot == ArmorSlot::Helmet,
            Id::Item(id) => match id.armor() {
                Some(armor) => armor.slot == slot,
                None => false,
            },
        }
    }

    pub fn total_armor_value(&self) -> i32 {
        let mut protection: i32 = 0;
        let mut remaining: i32 = 0;
        let mut capacity: i32 = 0;

        for maybe_stack in self.armor {
            let Some(stack) = maybe_stack else { continue };
            let piece = match stack.id {
                Id::Item(id) => match id.armor() {
                    Some(piece) => piece,
                    None => continue,
                },
                Id::Block(_) => continue,
            };
            let max: i32 = i32::from(piece.max_damage());
            remaining += max - i32::from(stack.meta);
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
                let wears = match stack.id {
                    Id::Item(id) => id.armor().is_some(),
                    Id::Block(_) => false,
                };
                if !wears {
                    continue;
                }
                stack.damage(amount);
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }

    pub fn select_hotbar(&mut self, index: u8) {
        if index < hotbar_size {
            self.selected = index;
        }
    }

    pub fn cycle_hotbar(&mut self, delta: i32) {
        let step: i32 = if delta > 0 {
            1
        } else if delta < 0 {
            -1
        } else {
            0
        };
        let wrapped = (i32::from(self.selected) - step).rem_euclid(i32::from(hotbar_size));
        self.selected = wrapped as u8;
    }

    fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(|slot| slot.is_none())
    }

    fn matching_slot(&self, id: Id, meta: u16, limit: u8) -> Option<usize> {
        self.slots.iter().position(|slot| match slot {
            Some(stack) => stack.id.eql(id) && stack.meta == meta && stack.count < limit,
            None => false,
        })
    }

    pub fn add_stack(&mut self, stack: ItemStack) -> u8 {
        let mut remaining = stack.count;
        let limit = stack.id.max_stack_size();

        while remaining > 0 {
            let Some(slot_index) = self
                .matching_slot(stack.id, stack.meta, limit)
                .or_else(|| self.first_empty_slot())
            else {
                break;
            };
            let slot = &mut self.slots[slot_index];
            let existing: u8 = match slot {
                Some(existing) => existing.count,
                None => 0,
            };
            let room = limit - existing;
            let added = room.min(remaining);
            *slot = Some(ItemStack {
                id: stack.id,
                count: existing + added,
                meta: stack.meta,
            });
            remaining -= added;
        }

        remaining
    }

    pub fn merge_stack(targets: &mut [&mut Option<ItemStack>], moving: &mut ItemStack) {
        let limit = moving.id.max_stack_size();

        if limit > 1 {
            for target in targets.iter_mut() {
                if moving.count == 0 {
                    break;
                }
                if let Some(existing) = target.as_mut() {
                    if existing.id != moving.id || existing.meta != moving.meta {
                        continue;
                    }

                    let total = u16::from(existing.count) + u16::from(moving.count);
                    if total <= u16::from(limit) {
                        existing.count = total as u8;
                        moving.count = 0;
                    } else if existing.count < limit {
                        moving.count -= limit - existing.count;
                        existing.count = limit;
                    }
                }
            }
        }

        if moving.count == 0 {
            return;
        }
        for target in targets.iter_mut() {
            if target.is_some() {
                continue;
            }
            **target = Some(*moving);
            moving.count = 0;
            return;
        }
    }

    pub fn consume_item(&mut self, id: Id) -> bool {
        for slot in &mut self.slots {
            let Some(stack) = slot else { continue };
            if stack.id != id {
                continue;
            }

            if stack.count <= 1 {
                *slot = None;
            } else {
                stack.count -= 1;
            }
            return true;
        }
        false
    }

    pub fn clear(&mut self) -> u32 {
        let mut removed: u32 = 0;
        for slot in &mut self.slots {
            if let Some(stack) = slot {
                removed += u32::from(stack.count);
            }
            *slot = None;
        }
        for slot in &mut self.armor {
            if let Some(stack) = slot {
                removed += u32::from(stack.count);
            }
            *slot = None;
        }
        removed
    }

    pub fn save_entry(slot: u8, stack: ItemStack) -> InventoryEntry {
        InventoryEntry {
            slot,
            id: stack.id.numeric(),
            count: stack.count,
            damage: stack.meta as i16,
            key: if stack.id.is_vanilla() { "" } else { stack.id.key() },
        }
    }

    pub fn stack_from_entry(entry: InventoryEntry) -> Option<ItemStack> {
        if entry.count == 0 {
            return None;
        }
        Some(ItemStack {
            id: Id::from_numeric(entry.id),
            count: entry.count,
            meta: entry.damage as u16,
        })
    }

    pub fn append_save_entries(&self, entries: &mut Vec<InventoryEntry>) {
        for (index, slot) in self.slots.iter().enumerate() {
            if let Some(stack) = slot {
                entries.push(Inventory::save_entry(index as u8, *stack));
            }
        }
        for (index, slot) in self.armor.iter().enumerate() {
            if let Some(stack) = slot {
                entries.push(Inventory::save_entry(armor_save_slot(index), *stack));
            }
        }
    }

    pub fn load_save_entries(&mut self, entries: &[InventoryEntry]) {
        self.slots = [None; size];
        self.armor = [None; armor_size];
        for entry in entries {
            if entry.slot >= armor_save_base {
                let index = entry.slot - armor_save_base;
                if usize::from(index) >= armor_size {
                    continue;
                }
                self.armor[armor_size - 1 - usize::from(index)] = Inventory::stack_from_entry(*entry);
                continue;
            }
            if usize::from(entry.slot) >= self.slots.len() {
                continue;
            }
            self.slots[usize::from(entry.slot)] = Inventory::stack_from_entry(*entry);
        }
    }
}

const armor_save_base: u8 = 100;

fn armor_save_slot(index: usize) -> u8 {
    armor_save_base + (armor_size - 1 - index) as u8
}

// ---------------------------------------------------------------------------
// Tests (ported from `Inventory.zig`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merged_stack_tops_up_matching_slots_before_taking_an_empty_one() {
        let mut slots: [Option<ItemStack>; 4] = [None; 4];
        slots[0] = Some(Stack::new(Id::block(Block::planks), 60));
        slots[2] = Some(Stack::new(Id::block(Block::planks), 62));

        let mut targets = slots.each_mut();

        let mut moving = Stack::new(Id::block(Block::planks), 10);
        Inventory::merge_stack(&mut targets, &mut moving);

        assert_eq!(0, moving.count);
        assert_eq!(64, slots[0].unwrap().count);
        assert_eq!(64, slots[2].unwrap().count);
        assert_eq!(4, slots[1].unwrap().count);
        assert!(slots[3].is_none());
    }

    #[test]
    fn a_merged_stack_skips_slots_holding_something_else() {
        let mut slots: [Option<ItemStack>; 3] = [None; 3];
        slots[0] = Some(Stack::new(Id::block(Block::stone), 1));
        slots[1] = Some(ItemStack {
            id: Id::block(Block::planks),
            count: 1,
            meta: 3,
        });

        let mut targets = slots.each_mut();

        let mut moving = Stack::new(Id::block(Block::planks), 5);
        Inventory::merge_stack(&mut targets, &mut moving);

        assert_eq!(0, moving.count);
        assert_eq!(1, slots[1].unwrap().count);
        assert_eq!(5, slots[2].unwrap().count);
    }

    #[test]
    fn an_unstackable_item_never_tops_up_it_only_takes_an_empty_slot() {
        let mut slots: [Option<ItemStack>; 2] = [None; 2];
        slots[0] = Some(Stack::new(Id::item(Item::pickaxe_iron), 1));

        let mut targets = slots.each_mut();

        let mut moving = ItemStack {
            id: Id::item(Item::pickaxe_iron),
            count: 1,
            meta: 12,
        };
        Inventory::merge_stack(&mut targets, &mut moving);

        assert_eq!(0, moving.count);
        assert_eq!(1, slots[0].unwrap().count);
        assert_eq!(12, slots[1].unwrap().meta);
    }

    #[test]
    fn a_merge_with_nowhere_left_to_go_leaves_the_remainder_behind() {
        let mut slots: [Option<ItemStack>; 2] = [
            Some(Stack::new(Id::block(Block::planks), 64)),
            Some(Stack::new(Id::block(Block::stone), 64)),
        ];

        let mut targets = slots.each_mut();

        let mut moving = Stack::new(Id::block(Block::planks), 7);
        Inventory::merge_stack(&mut targets, &mut moving);

        assert_eq!(7, moving.count);
        assert_eq!(64, slots[0].unwrap().count);
    }

    #[test]
    fn an_inventory_round_trips_through_the_save_format() {
        let mut inv = Inventory::default();
        inv.slots[0] = Some(Stack::new(Id::block(Block::stone), 64));
        inv.slots[4] = Some(ItemStack {
            id: Id::block(Block::log),
            count: 12,
            meta: 2,
        });
        inv.slots[9] = Some(Stack::new(Id::item(Item::diamond), 3));

        let mut entries = Vec::new();
        inv.append_save_entries(&mut entries);
        assert_eq!(3, entries.len());

        let mut restored = Inventory::default();
        restored.load_save_entries(&entries);
        assert_eq!(inv.slots[0], restored.slots[0]);
        assert_eq!(inv.slots[4], restored.slots[4]);
        assert_eq!(inv.slots[9], restored.slots[9]);
        assert_eq!(None, restored.slots[1]);
    }

    #[test]
    fn worn_armour_round_trips_through_the_originals_100_and_up_slot_numbering() {
        let mut inv = Inventory::default();
        inv.armor[ArmorSlot::Helmet as usize] = Some(ItemStack {
            id: Id::item(Item::helmet_iron),
            count: 1,
            meta: 40,
        });
        inv.armor[ArmorSlot::Boots as usize] = Some(Stack::new(Id::item(Item::boots_diamond), 1));

        let mut entries = Vec::new();
        inv.append_save_entries(&mut entries);

        assert_eq!(103, entries[0].slot);
        assert_eq!(100, entries[1].slot);
        assert_eq!(40, entries[0].damage);

        let mut restored = Inventory::default();
        restored.load_save_entries(&entries);
        assert_eq!(inv.armor, restored.armor);
    }
}
