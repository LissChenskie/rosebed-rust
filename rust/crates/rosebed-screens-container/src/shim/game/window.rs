//! PORT-STUB: stands in for `src/game/Window.zig`.
//!
//! The container screens and their tests use the window as a list of slots
//! that point back into the inventories being displayed, plus the store and
//! crafting-grid builders. `Slot.stack` is the Rust equivalent of Zig's
//! `?*?world.Stack`: an optional raw pointer to the backing stack slot.
//! Clicking, quick-moving and crafting-result logic are not needed here.
//!
//! The crafting grid is kept as a raw pointer and length instead of a
//! `&mut [Option<Stack>]` so the tests can keep reading the grid after
//! handing it to the window.

#![allow(dead_code)]

use crate::shim::game::inventory::Inventory;
use crate::shim::world::Stack;
use crate::shim::world::item::ArmorSlot;

const SLOT_CAP: usize = 90;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Plain,
    Armor,
    CraftInput,
    CraftResult,
    Output,
    Chest,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    pub stack: Option<*mut Option<Stack>>,
    pub kind: Kind,
    pub armor: Option<ArmorSlot>,
}

pub struct Window {
    pub slots: [Slot; SLOT_CAP],
    pub count: usize,
    pub grid: (*mut Option<Stack>, usize),
    pub grid_side: u8,
    pub store_count: usize,
}

impl Window {
    pub const PLAYER_SLOT_COUNT: usize = Inventory::SIZE;

    pub const MAX_SLOTS: usize = SLOT_CAP;
    pub const OUTSIDE_SLOT: i16 = -999;
    pub const CRAFTING_GRID: usize = 4;
    pub const CRAFTING_SIDE: u8 = 2;
    pub const WORKBENCH_GRID: usize = 9;
    pub const WORKBENCH_SIDE: u8 = 3;
}

impl Default for Window {
    fn default() -> Self {
        Window {
            slots: [Slot::default(); SLOT_CAP],
            count: 0,
            grid: (std::ptr::null_mut(), 0),
            grid_side: 0,
            store_count: 0,
        }
    }
}

impl Window {
    pub fn add(&mut self, slot: Slot) {
        if self.count >= Self::MAX_SLOTS {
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
                ..Slot::default()
            });
            index += 1;
        }
        index = 0;
        while index < Inventory::HOTBAR_SIZE {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut Option<Stack>),
                ..Slot::default()
            });
            index += 1;
        }
    }

    pub fn add_store(&mut self, slots: &mut [Option<Stack>], kind: Kind) {
        for slot in slots {
            self.add(Slot {
                stack: Some(slot as *mut Option<Stack>),
                kind,
                ..Slot::default()
            });
        }
        self.store_count = self.count;
    }

    pub fn add_grid(&mut self, grid: &mut [Option<Stack>], side: u8) {
        self.grid = (grid.as_mut_ptr(), grid.len());
        self.grid_side = side;
        self.add(Slot {
            kind: Kind::CraftResult,
            ..Slot::default()
        });
        for slot in grid {
            self.add(Slot {
                stack: Some(slot as *mut Option<Stack>),
                kind: Kind::CraftInput,
                ..Slot::default()
            });
        }
    }
}
