//! Port of `src/game/Window.zig`.
//!
//! The Zig file depends on `world` (`Stack`, `Id`, `item.ArmorSlot`),
//! `Inventory.zig` and `crafting.zig`. All of those are ported in
//! `rosebed-inventory`, which re-exports the real `rosebed-block` /
//! `rosebed-item` registries and carries the `Id`/`Stack` pair from
//! `src/world/block.zig`. The `world`, `inventory` and `crafting` modules
//! below re-export that work so the port keeps the Zig module layout.

use self::inventory::Inventory;
use self::world::item::{ArmorSlot, Item};
use self::world::{Id, Stack};

// ---------------------------------------------------------------------------
// Re-exports of the ported `world`, `Inventory` and `crafting` modules
// ---------------------------------------------------------------------------

/// The `world` types Window.zig uses: `Id`/`Stack` and `item.ArmorSlot`.
///
/// `rosebed-block`'s own `Id`/`Stack` are still bound to its stub item
/// module, so `rosebed-inventory` mirrors them on top of the real
/// `rosebed-block` / `rosebed-item` registries; the types below are those
/// mirrored ones.
pub mod world {
    pub use rosebed_inventory::inventory::{Block, Id, Item, Stack};

    pub mod item {
        pub use rosebed_inventory::inventory::{ArmorSlot, Item};
    }
}

/// Re-export of `src/game/Inventory.zig`'s port.
pub mod inventory {
    pub use rosebed_inventory::inventory::*;
}

/// Re-export of `src/game/crafting.zig`'s port.
pub mod crafting {
    pub use rosebed_inventory::crafting::{consume, find_match};
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------

pub const PLAYER_SLOT_COUNT: usize = inventory::size;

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
        let mut index = inventory::hotbar_size as usize;
        while index < inventory::size {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut Option<Stack>),
                kind: Kind::Plain,
                armor: None,
            });
            index += 1;
        }
        index = 0;
        while index < inventory::hotbar_size as usize {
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
        self.count - inventory::hotbar_size as usize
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
        if !result.id.eql(Id::Item(Item::map)) {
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

        // SAFETY: every slot in the range points at a distinct live stack for
        // this window's lifetime, so handing out one `&mut` per slot is sound.
        let mut targets: Vec<&mut Option<Stack>> = (0..range.end - range.start)
            .filter_map(|step| {
                let index = if range.reverse {
                    range.end - 1 - step
                } else {
                    range.start + step
                };
                let stack = self.slots[index].stack?;
                Some(unsafe { &mut *stack })
            })
            .collect();

        if self.slots[from].kind == Kind::CraftResult {
            let Some(mut result) = crafting::find_match(&self.grid[..], self.grid_side) else {
                return Outcome::default();
            };
            self.stamp_minted(&mut result);
            let mut moving = result;
            Inventory::merge_stack(&mut targets, &mut moving);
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
        Inventory::merge_stack(&mut targets, &mut moving);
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

    const ARMOR_PIECES: [ArmorSlot; 4] = [
        ArmorSlot::Helmet,
        ArmorSlot::Chestplate,
        ArmorSlot::Leggings,
        ArmorSlot::Boots,
    ];

    fn armor_piece(index: usize) -> ArmorSlot {
        ARMOR_PIECES[index]
    }

    #[test]
    fn the_player_window_lays_its_slots_out_the_way_vanilla_numbers_them() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];

        inventory.slots[0] = Some(Stack::new(Id::Block(Block::stone), 5));
        inventory.slots[9] = Some(Stack::new(Id::Block(Block::dirt), 7));
        inventory.armor[0] = Some(Stack::new(Id::Item(Item::helmet_iron), 1));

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
        for piece in 0..inventory::armor_size {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(armor_piece(piece)),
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
                .eql(Id::Item(Item::helmet_iron))
        );
        assert!(window.stack_at(9).unwrap().id.eql(Id::Block(Block::dirt)));
        assert!(window.stack_at(36).unwrap().id.eql(Id::Block(Block::stone)));
    }

    #[test]
    fn picking_a_stack_up_and_putting_it_back_down_goes_through_the_carried_slot() {
        let mut inventory = Inventory::default();
        let mut grid: [Option<Stack>; CRAFTING_GRID] = [None; CRAFTING_GRID];
        inventory.slots[0] = Some(Stack::new(Id::Block(Block::stone), 5));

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
        for piece in 0..inventory::armor_size {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(armor_piece(piece)),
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
        for piece in 0..inventory::armor_size {
            window.add(Slot {
                stack: Some(&mut inventory.armor[piece] as *mut Option<Stack>),
                kind: Kind::Armor,
                armor: Some(armor_piece(piece)),
            });
        }
        window.add_player(&mut inventory);

        let mut carried: Option<Stack> = Some(Stack::new(Id::Item(Item::helmet_iron), 1));
        window.click(6, Click::Left, false, &mut carried);
        assert!(carried.is_some());

        window.click(5, Click::Left, false, &mut carried);
        assert!(carried.is_none());
        assert!(
            inventory.armor[0]
                .unwrap()
                .id
                .eql(Id::Item(Item::helmet_iron))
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

        let mut carried: Option<Stack> = Some(Stack::new(Id::Block(Block::sand), 3));
        let thrown = window
            .click(OUTSIDE_SLOT, Click::Right, false, &mut carried)
            .thrown
            .unwrap();

        assert_eq!(1, thrown.count);
        assert_eq!(2, carried.unwrap().count);
    }
}
