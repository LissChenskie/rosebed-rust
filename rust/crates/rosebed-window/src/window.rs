//! Port of `src/game/Window.zig`.
//!
//! The Zig file only depends on `world` (`Stack`, `Id`, `item.ArmorSlot`),
//! `Inventory.zig` and `crafting.zig`. None of those are ported into this
//! crate yet, so the `world`, `inventory` and `crafting` modules below are
//! local PORT-STUB shims that model exactly the pieces this file uses.

use self::inventory::Inventory;
use self::world::item::{ArmorSlot, Item};
use self::world::{Id, Stack};

// ---------------------------------------------------------------------------
// PORT-STUB shims
// ---------------------------------------------------------------------------

// PORT-STUB: `src/world/block.zig` + `src/world/item.zig` (the parts of
// `world` that Window.zig touches). `Block` and `Item` keep the real numeric
// ids but only the variants used by this file are named. `Item::armor` /
// `Item::max_stack_size` only model the items Window.zig's tests exercise;
// everything else falls back to the vanilla defaults.
pub mod world {
    // PORT-STUB: `world.Block` (`src/world/block.zig`).
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Block(pub u8);

    impl Block {
        pub const STONE: Block = Block(1);
        pub const DIRT: Block = Block(3);
        pub const SAND: Block = Block(12);
        pub const PUMPKIN: Block = Block(86);
    }

    // PORT-STUB: `world.item` (`src/world/item.zig`).
    pub mod item {
        // PORT-STUB: `world.Item` (`src/world/item.zig`).
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct Item(pub u16);

        impl Item {
            pub const HELMET_IRON: Item = Item(306);
            pub const MAP: Item = Item(358);

            // PORT-STUB: `Item.armor`: only the armour Window.zig's tests
            // touch is modelled.
            pub fn armor(self) -> Option<Armor> {
                if self == Item::HELMET_IRON {
                    Some(Armor {
                        slot: ArmorSlot::Helmet,
                    })
                } else {
                    None
                }
            }

            // PORT-STUB: `Item.maxStackSize`: the registry-driven original is
            // collapsed to the vanilla defaults for the modelled items.
            pub fn max_stack_size(self) -> u8 {
                if self == Item::HELMET_IRON || self == Item::MAP {
                    1
                } else {
                    64
                }
            }
        }

        // PORT-STUB: `world.item.ArmorSlot`.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        #[repr(u8)]
        pub enum ArmorSlot {
            #[default]
            Helmet = 0,
            Chestplate = 1,
            Leggings = 2,
            Boots = 3,
        }

        impl ArmorSlot {
            /// Mirrors `@fromBackingInt` over the `enum(u2)`.
            pub fn from_backing_int(value: u8) -> ArmorSlot {
                match value {
                    0 => ArmorSlot::Helmet,
                    1 => ArmorSlot::Chestplate,
                    2 => ArmorSlot::Leggings,
                    3 => ArmorSlot::Boots,
                    _ => panic!("invalid ArmorSlot backing int"),
                }
            }
        }

        // PORT-STUB: `world.item.Armor` (only the field Window.zig uses).
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct Armor {
            pub slot: ArmorSlot,
        }
    }

    // PORT-STUB: `world.Id`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Id {
        Block(Block),
        Item(item::Item),
    }

    impl Id {
        pub fn eql(self, other: Id) -> bool {
            self == other
        }

        pub fn max_stack_size(self) -> u8 {
            match self {
                Id::Block(_) => 64,
                Id::Item(id) => id.max_stack_size(),
            }
        }
    }

    // PORT-STUB: `world.Stack`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }

    impl Stack {
        pub fn new(id: Id, count: u8) -> Stack {
            Stack {
                id,
                count,
                meta: 0,
            }
        }
    }
}

// PORT-STUB: `src/game/Inventory.zig`, limited to what Window.zig uses.
pub mod inventory {
    use super::world::{Id, Stack, item::ArmorSlot};

    // PORT-STUB: `Inventory.zig`. `selected` is omitted because Window.zig
    // never touches it.
    #[derive(Clone, Debug)]
    pub struct Inventory {
        pub slots: [Option<Stack>; Inventory::SIZE],
        pub armor: [Option<Stack>; Inventory::ARMOR_SIZE],
    }

    impl Default for Inventory {
        fn default() -> Inventory {
            Inventory {
                slots: std::array::from_fn(|_| None),
                armor: std::array::from_fn(|_| None),
            }
        }
    }

    impl Inventory {
        pub const HOTBAR_SIZE: usize = 9;
        pub const SIZE: usize = 36;
        pub const ARMOR_SIZE: usize = 4;

        // PORT-STUB: `Inventory.fitsArmorSlot`: the item-armour lookup is
        // provided by the `world` shim above.
        pub fn fits_armor_slot(stack: Stack, slot: ArmorSlot) -> bool {
            match stack.id {
                Id::Block(id) => id == super::world::Block::PUMPKIN && slot == ArmorSlot::Helmet,
                Id::Item(id) => match id.armor() {
                    Some(armor) => armor.slot == slot,
                    None => false,
                },
            }
        }

        /// Ported faithfully from `Inventory.mergeStack`.
        pub fn merge_stack(targets: &[*mut Option<Stack>], moving: &mut Stack) {
            let limit = moving.id.max_stack_size();

            if limit > 1 {
                for target in targets {
                    if moving.count == 0 {
                        break;
                    }
                    // SAFETY: every target points at a live inventory slot for
                    // the duration of the window that owns it.
                    if let Some(existing) = unsafe { &mut **target } {
                        if !existing.id.eql(moving.id) || existing.meta != moving.meta {
                            continue;
                        }

                        let total = existing.count as u16 + moving.count as u16;
                        if total <= limit as u16 {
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
            for target in targets {
                // SAFETY: see above.
                if unsafe { (**target).is_some() } {
                    continue;
                }
                unsafe { **target = Some(*moving) };
                moving.count = 0;
                return;
            }
        }
    }
}

// PORT-STUB: `src/game/crafting.zig`, limited to what Window.zig uses.
pub mod crafting {
    use super::world::Stack;

    // PORT-STUB: `crafting.findMatch`.
    //
    // The recipe tables of `crafting.zig` are not ported here. Window.zig's
    // own tests only look up grids that are entirely empty, and the real
    // `findMatch` returns null for those, so this keeps their behavior.
    pub fn find_match(grid: &[Option<Stack>], size: u8) -> Option<Stack> {
        let _ = (grid, size);
        None
    }

    /// Ported faithfully from `crafting.consume`.
    pub fn consume(grid: &mut [Option<Stack>]) {
        for slot in grid {
            if let Some(stack) = slot {
                stack.count -= 1;
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------

pub const PLAYER_SLOT_COUNT: usize = Inventory::SIZE;

pub const MAX_SLOTS: usize = 90;
pub const OUTSIDE_SLOT: i16 = -999;
pub const CRAFTING_GRID: usize = 4;
pub const CRAFTING_SIDE: u8 = 2;
pub const WORKBENCH_GRID: usize = 9;
pub const WORKBENCH_SIDE: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Plain,
    Armor,
    CraftInput,
    CraftResult,
    Output,
    Chest,
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub stack: Option<*mut Option<Stack>>,
    pub kind: Kind,
    pub armor: Option<ArmorSlot>,
}

impl Default for Slot {
    fn default() -> Slot {
        Slot {
            stack: None,
            kind: Kind::Plain,
            armor: None,
        }
    }
}

#[derive(Debug)]
pub struct Window<'a> {
    pub slots: [Slot; MAX_SLOTS],
    pub count: usize,
    pub grid: &'a mut [Option<Stack>],
    pub grid_side: u8,
    pub store_count: usize,
    pub minted_map: Option<u16>,
}

impl<'a> Default for Window<'a> {
    fn default() -> Window<'a> {
        Window {
            slots: [Slot::default(); MAX_SLOTS],
            count: 0,
            grid: Default::default(),
            grid_side: 0,
            store_count: 0,
            minted_map: None,
        }
    }
}

impl<'a> Window<'a> {
    pub fn add(&mut self, slot: Slot) {
        if self.count >= MAX_SLOTS {
            return;
        }
        self.slots[self.count] = slot;
        self.count += 1;
    }

    pub fn add_player(&mut self, inventory: &mut Inventory) {
        let mut index = Inventory::HOTBAR_SIZE;
        while index < Inventory::SIZE {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut Option<Stack>),
                kind: Kind::Plain,
                armor: None,
            });
            index += 1;
        }
        index = 0;
        while index < Inventory::HOTBAR_SIZE {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut Option<Stack>),
                kind: Kind::Plain,
                armor: None,
            });
            index += 1;
        }
    }

    pub fn player_start(&self) -> usize {
        self.count - PLAYER_SLOT_COUNT
    }

    pub fn hotbar_start(&self) -> usize {
        self.count - Inventory::HOTBAR_SIZE
    }

    pub fn stack_at(&self, index: usize) -> Option<Stack> {
        if index >= self.count {
            return None;
        }
        let slot = self.slots[index];
        if slot.kind == Kind::CraftResult {
            if self.grid.is_empty() {
                return None;
            }
            return crafting::find_match(&self.grid[..], self.grid_side);
        }
        let held = slot.stack?;
        // SAFETY: a non-null slot stack points at a live stack owned by the
        // inventory/grid/store this window was built from.
        unsafe { *held }
    }

    pub fn add_store(&mut self, slots: &mut [Option<Stack>], kind: Kind) {
        for slot in slots {
            self.add(Slot {
                stack: Some(slot as *mut Option<Stack>),
                kind,
                armor: None,
            });
        }
        self.store_count = self.count;
    }

    pub fn add_grid(&mut self, grid: &'a mut [Option<Stack>], side: u8) {
        self.grid = grid;
        self.grid_side = side;
        self.add(Slot {
            kind: Kind::CraftResult,
            ..Slot::default()
        });
        let mut offset = 0;
        while offset < self.grid.len() {
            let stack = &mut self.grid[offset] as *mut Option<Stack>;
            self.add(Slot {
                stack: Some(stack),
                kind: Kind::CraftInput,
                armor: None,
            });
            offset += 1;
        }
    }

    pub fn click(
        &mut self,
        index: i16,
        button: Click,
        shift: bool,
        carried: &mut Option<Stack>,
    ) -> Outcome {
        if index == OUTSIDE_SLOT {
            return Outcome {
                thrown: throw_carried(button, carried),
                ..Outcome::default()
            };
        }

        if index < 0 || index as usize >= self.count {
            return Outcome::default();
        }
        let at = index as usize;

        if shift {
            return self.quick_move(at);
        }

        match self.slots[at].kind {
            Kind::CraftResult => Outcome {
                crafted: self.take_result(carried),
                ..Outcome::default()
            },
            Kind::Output => Outcome {
                smelted: self.take_output(at, button, carried),
                ..Outcome::default()
            },
            _ => {
                self.plain_click(at, button, carried);
                Outcome::default()
            }
        }
    }

    fn take_output(
        &mut self,
        at: usize,
        button: Click,
        carried: &mut Option<Stack>,
    ) -> Option<Stack> {
        let storage = self.slots[at].stack?;
        // SAFETY: the slot points at a live stack for this window's lifetime.
        Window::take_into(unsafe { &mut *storage }, button, carried)
    }

    pub fn take_into(
        storage: &mut Option<Stack>,
        button: Click,
        carried: &mut Option<Stack>,
    ) -> Option<Stack> {
        let ready = (*storage)?;
        let taken = if button == Click::Left {
            ready.count
        } else {
            (ready.count + 1) / 2
        };

        if let Some(held) = carried {
            if !held.id.eql(ready.id) || held.meta != ready.meta {
                return None;
            }
            if held.count as u16 + taken as u16 > ready.id.max_stack_size() as u16 {
                return None;
            }
            held.count += taken;
        } else {
            *carried = Some(Stack {
                id: ready.id,
                count: taken,
                meta: ready.meta,
            });
        }

        let stored = storage.as_mut().unwrap();
        stored.count -= taken;
        if stored.count == 0 {
            *storage = None;
        }
        Some(Stack {
            id: ready.id,
            count: taken,
            meta: ready.meta,
        })
    }

    fn plain_click(&mut self, at: usize, button: Click, carried: &mut Option<Stack>) {
        Window::click_slot(self.slots[at], button, carried);
    }

    pub fn click_slot(slot: Slot, button: Click, carried: &mut Option<Stack>) {
        let Some(storage) = slot.stack else {
            return;
        };
        // SAFETY: the slot points at a live stack for the caller's lifetime.
        let storage = unsafe { &mut *storage };

        if let Some(existing) = storage.as_mut() {
            if let Some(held) = carried.as_mut() {
                if existing.id.eql(held.id) && existing.meta == held.meta {
                    let room = limit_of(slot, *existing).saturating_sub(existing.count);
                    let amount = if button == Click::Left { held.count } else { 1 }.min(room);
                    existing.count += amount;
                    held.count -= amount;
                    if held.count == 0 {
                        *carried = None;
                    }
                    return;
                }
                if !accepts(slot, *held) {
                    return;
                }
                let swapped = *existing;
                *storage = Some(*held);
                *carried = Some(swapped);
                return;
            }
            let amount = if button == Click::Left {
                existing.count
            } else {
                (existing.count + 1) / 2
            };
            *carried = Some(Stack {
                id: existing.id,
                count: amount,
                meta: existing.meta,
            });
            existing.count -= amount;
            if existing.count == 0 {
                *storage = None;
            }
            return;
        }

        let Some(held) = carried.as_mut() else {
            return;
        };
        if !accepts(slot, *held) {
            return;
        }
        let amount = if button == Click::Left { held.count } else { 1 }.min(limit_of(slot, *held));
        *storage = Some(Stack {
            id: held.id,
            count: amount,
            meta: held.meta,
        });
        held.count -= amount;
        if held.count == 0 {
            *carried = None;
        }
    }

    fn stamp_minted(&mut self, result: &mut Stack) {
        let Some(meta) = self.minted_map else {
            return;
        };
        if !result.id.eql(Id::Item(Item::MAP)) {
            return;
        }
        result.meta = meta;
    }

    fn take_result(&mut self, carried: &mut Option<Stack>) -> Option<Stack> {
        let mut result = crafting::find_match(&self.grid[..], self.grid_side)?;
        self.stamp_minted(&mut result);
        if let Some(held) = carried.as_mut() {
            if !held.id.eql(result.id) || held.meta != result.meta {
                return None;
            }
            if held.count as u16 + result.count as u16 > result.id.max_stack_size() as u16 {
                return None;
            }
            held.count += result.count;
        } else {
            *carried = Some(result);
        }
        crafting::consume(&mut self.grid[..]);
        Some(result)
    }

    fn quick_range(&self, from: usize) -> Range {
        let player_start = self.player_start();
        let hotbar_start = self.hotbar_start();

        if from < player_start {
            let reverse = matches!(
                self.slots[from].kind,
                Kind::CraftResult | Kind::Output | Kind::Chest
            );
            return Range {
                start: player_start,
                end: self.count,
                reverse,
            };
        }

        if self.store_count > 0 {
            return Range {
                start: 0,
                end: self.store_count,
                reverse: false,
            };
        }

        if from < hotbar_start {
            return Range {
                start: hotbar_start,
                end: self.count,
                reverse: false,
            };
        }
        Range {
            start: player_start,
            end: hotbar_start,
            reverse: false,
        }
    }

    fn quick_move(&mut self, from: usize) -> Outcome {
        let range = self.quick_range(from);

        let mut targets: [*mut Option<Stack>; MAX_SLOTS] = [std::ptr::null_mut(); MAX_SLOTS];
        let mut count: usize = 0;
        for step in 0..range.end - range.start {
            let index = if range.reverse {
                range.end - 1 - step
            } else {
                range.start + step
            };
            let Some(stack) = self.slots[index].stack else {
                continue;
            };
            targets[count] = stack;
            count += 1;
        }

        if self.slots[from].kind == Kind::CraftResult {
            let Some(mut result) = crafting::find_match(&self.grid[..], self.grid_side) else {
                return Outcome::default();
            };
            self.stamp_minted(&mut result);
            let mut moving = result;
            Inventory::merge_stack(&targets[0..count], &mut moving);
            if moving.count == result.count {
                return Outcome::default();
            }
            crafting::consume(&mut self.grid[..]);
            return Outcome {
                crafted: Some(Stack {
                    id: result.id,
                    count: result.count - moving.count,
                    meta: result.meta,
                }),
                ..Outcome::default()
            };
        }

        let Some(source) = self.slots[from].stack else {
            return Outcome::default();
        };
        // SAFETY: the slot points at a live stack for this window's lifetime.
        let Some(mut moving) = (unsafe { *source }) else {
            return Outcome::default();
        };
        let before = moving.count;
        Inventory::merge_stack(&targets[0..count], &mut moving);
        // SAFETY: see above.
        unsafe {
            *source = if moving.count == 0 {
                None
            } else {
                Some(moving)
            }
        };

        if self.slots[from].kind != Kind::Output || moving.count == before {
            return Outcome::default();
        }
        Outcome {
            smelted: Some(Stack {
                id: moving.id,
                count: before - moving.count,
                meta: moving.meta,
            }),
            ..Outcome::default()
        }
    }
}

fn accepts(slot: Slot, stack: Stack) -> bool {
    let Some(piece) = slot.armor else {
        return true;
    };
    Inventory::fits_armor_slot(stack, piece)
}

fn limit_of(slot: Slot, stack: Stack) -> u8 {
    if slot.armor.is_some() {
        return 1;
    }
    stack.id.max_stack_size()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Click {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Outcome {
    pub thrown: Option<Stack>,
    pub crafted: Option<Stack>,
    pub smelted: Option<Stack>,
}

pub fn throw_carried(button: Click, carried: &mut Option<Stack>) -> Option<Stack> {
    let held = (*carried)?;
    let drop_count = if button == Click::Left { held.count } else { 1 };
    let kept = held.count - drop_count;
    *carried = if kept == 0 {
        None
    } else {
        Some(Stack {
            id: held.id,
            count: kept,
            meta: held.meta,
        })
    };
    Some(Stack {
        id: held.id,
        count: drop_count,
        meta: held.meta,
    })
}

struct Range {
    start: usize,
    end: usize,
    reverse: bool,
}

#[cfg(test)]
mod tests {
    use super::inventory::Inventory;
    use super::world::item::{ArmorSlot, Item};
    use super::world::{Block, Id, Stack};
    use super::*;

    #[test]
    fn the_player_window_lays_its_slots_out_the_way_vanilla_numbers_them() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];

        inventory.slots[0] = Some(Stack::new(Id::Block(Block::STONE), 5));
        inventory.slots[9] = Some(Stack::new(Id::Block(Block::DIRT), 7));
        inventory.armor[0] = Some(Stack::new(Id::Item(Item::HELMET_IRON), 1));

        let grid_slots: [*mut Option<Stack>; CRAFTING_GRID] =
            std::array::from_fn(|slot| &mut grid[slot] as *mut Option<Stack>);
        let mut window = Window {
            grid: &mut grid,
            grid_side: CRAFTING_SIDE,
            ..Window::default()
        };
        window.add(Slot {
            kind: Kind::CraftResult,
            ..Slot::default()
        });
        for slot in 0..CRAFTING_GRID {
            window.add(Slot {
                stack: Some(grid_slots[slot]),
                kind: Kind::CraftInput,
                ..Slot::default()
            });
        }
        for piece in 0..Inventory::ARMOR_SIZE {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(ArmorSlot::from_backing_int(piece as u8)),
            });
        }
        window.add_player(&mut inventory);

        assert_eq!(45, window.count);
        assert_eq!(9, window.player_start());
        assert!(
            window
                .stack_at(5)
                .unwrap()
                .id
                .eql(Id::Item(Item::HELMET_IRON))
        );
        assert!(window.stack_at(9).unwrap().id.eql(Id::Block(Block::DIRT)));
        assert!(window.stack_at(36).unwrap().id.eql(Id::Block(Block::STONE)));
    }

    #[test]
    fn picking_a_stack_up_and_putting_it_back_down_goes_through_the_carried_slot() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];
        inventory.slots[0] = Some(Stack::new(Id::Block(Block::STONE), 5));

        let grid_slots: [*mut Option<Stack>; CRAFTING_GRID] =
            std::array::from_fn(|slot| &mut grid[slot] as *mut Option<Stack>);
        let mut window = Window {
            grid: &mut grid,
            grid_side: CRAFTING_SIDE,
            ..Window::default()
        };
        window.add(Slot {
            kind: Kind::CraftResult,
            ..Slot::default()
        });
        for slot in 0..CRAFTING_GRID {
            window.add(Slot {
                stack: Some(grid_slots[slot]),
                kind: Kind::CraftInput,
                ..Slot::default()
            });
        }
        for piece in 0..Inventory::ARMOR_SIZE {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(ArmorSlot::from_backing_int(piece as u8)),
            });
        }
        window.add_player(&mut inventory);

        let mut carried: Option<Stack> = None;
        window.click(36, Click::Left, false, &mut carried);
        assert_eq!(5, carried.unwrap().count);
        assert!(inventory.slots[0].is_none());

        window.click(9, Click::Left, false, &mut carried);
        assert!(carried.is_none());
        assert_eq!(5, inventory.slots[9].unwrap().count);
    }

    #[test]
    fn a_helmet_only_goes_in_the_helmet_slot() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];

        let grid_slots: [*mut Option<Stack>; CRAFTING_GRID] =
            std::array::from_fn(|slot| &mut grid[slot] as *mut Option<Stack>);
        let mut window = Window {
            grid: &mut grid,
            grid_side: CRAFTING_SIDE,
            ..Window::default()
        };
        window.add(Slot {
            kind: Kind::CraftResult,
            ..Slot::default()
        });
        for slot in 0..CRAFTING_GRID {
            window.add(Slot {
                stack: Some(grid_slots[slot]),
                kind: Kind::CraftInput,
                ..Slot::default()
            });
        }
        for piece in 0..Inventory::ARMOR_SIZE {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(ArmorSlot::from_backing_int(piece as u8)),
            });
        }
        window.add_player(&mut inventory);

        let mut carried: Option<Stack> = Some(Stack::new(Id::Item(Item::HELMET_IRON), 1));
        window.click(6, Click::Left, false, &mut carried);
        assert!(carried.is_some());

        window.click(5, Click::Left, false, &mut carried);
        assert!(carried.is_none());
        assert!(
            inventory.armor[0]
                .unwrap()
                .id
                .eql(Id::Item(Item::HELMET_IRON))
        );
    }

    #[test]
    fn throwing_a_stack_out_of_the_window_hands_it_back_to_be_dropped() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];

        let mut window = Window {
            grid: &mut grid,
            grid_side: CRAFTING_SIDE,
            ..Window::default()
        };
        window.add_player(&mut inventory);

        let mut carried: Option<Stack> = Some(Stack::new(Id::Block(Block::SAND), 3));
        let thrown = window
            .click(OUTSIDE_SLOT, Click::Right, false, &mut carried)
            .thrown
            .unwrap();

        assert_eq!(1, thrown.count);
        assert_eq!(2, carried.unwrap().count);
    }
}
