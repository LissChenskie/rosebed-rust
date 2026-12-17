//! Port of `src/render/screen/crafting.zig`.
//!
//! The workbench screen. `!void` becomes `()` because the mesh operations
//! cannot fail.

use rosebed_gl::Gl;
use rosebed_gui::gui;
use rosebed_inventory::crafting;
use rosebed_inventory::inventory::{Inventory, ItemStack};

use crate::container;

pub const GRID_SIZE: u8 = crafting::workbench_grid_size;

const GRID_X: f32 = 30.0;
const GRID_Y: f32 = 17.0;
const RESULT_X: f32 = 124.0;
const RESULT_Y: f32 = 35.0;

const CRAFTING_LABEL_X: f32 = 28.0;
const CRAFTING_LABEL_Y: f32 = 6.0;
const INVENTORY_LABEL_X: f32 = 8.0;
const INVENTORY_LABEL_Y: f32 = container::HEIGHT - 96.0 + 2.0;

pub const SLOT_COUNT: usize =
    1 + GRID_SIZE as usize * GRID_SIZE as usize + container::PLAYER_SLOT_COUNT;

pub fn slots() -> [container::Slot; SLOT_COUNT] {
    let mut result: [container::Slot; SLOT_COUNT] = [container::Slot::default(); SLOT_COUNT];
    let mut n: usize = 0;
    result[n] = container::Slot {
        x: RESULT_X,
        y: RESULT_Y,
        kind: container::SlotKind::CraftResult,
        index: 0,
    };
    n += 1;
    for row in 0..GRID_SIZE as usize {
        for col in 0..GRID_SIZE as usize {
            result[n] = container::Slot {
                x: GRID_X + col as f32 * container::SLOT_PITCH,
                y: GRID_Y + row as f32 * container::SLOT_PITCH,
                kind: container::SlotKind::CraftInput,
                index: col + row * GRID_SIZE as usize,
            };
            n += 1;
        }
    }
    container::append_player_slots(&mut result[n..]);
    result
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    inventory: &Inventory,
    grid: [Option<ItemStack>; GRID_SIZE as usize * GRID_SIZE as usize],
    held: Option<ItemStack>,
) {
    container::begin(gl);
    container::draw_backdrop(gl, ui, &ui.textures.crafting);

    let craft_result = crafting::find_match(&grid, GRID_SIZE);
    let layout = slots();
    let mut stacks: [Option<ItemStack>; SLOT_COUNT] = [None; SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::CraftInput => grid[slot.index],
            container::SlotKind::CraftResult => craft_result,
            _ => unreachable!(),
        };
    }

    container::draw_contents(
        gl,
        ui,
        &layout,
        &stacks,
        &[
            container::Label {
                text: "Crafting",
                x: CRAFTING_LABEL_X,
                y: CRAFTING_LABEL_Y,
            },
            container::Label {
                text: "Inventory",
                x: INVENTORY_LABEL_X,
                y: INVENTORY_LABEL_Y,
            },
        ],
        held,
        container::HEIGHT,
    );
    container::end(gl);
}

#[cfg(test)]
mod tests {
    use rosebed_window::window::{self, Kind, Window};

    use super::*;

    #[test]
    fn the_workbench_screens_slots_line_up_with_the_protocol_window_slot_for_slot() {
        let mut grid: [Option<window::world::Stack>; window::WORKBENCH_GRID] =
            [None; window::WORKBENCH_GRID];
        let mut player = window::inventory::Inventory::default();

        let mut window = Window::default();
        window.add_grid(&mut grid, window::WORKBENCH_SIDE);
        window.add_player(&mut player);

        let screen = slots();
        assert_eq!(screen.len(), window.count);
        // The window borrows the crafting grid, so snapshot its slots before
        // reading the grid back in the loop below.
        let window_slots = window.slots;
        drop(window);
        for (index, slot) in screen.iter().enumerate() {
            match slot.kind {
                container::SlotKind::CraftResult => {
                    assert_eq!(Kind::CraftResult, window_slots[index].kind)
                }
                container::SlotKind::CraftInput => {
                    assert_eq!(
                        &raw mut grid[slot.index],
                        window_slots[index].stack.unwrap()
                    )
                }
                container::SlotKind::Inventory => {
                    assert_eq!(
                        &raw mut player.slots[slot.index],
                        window_slots[index].stack.unwrap()
                    )
                }
                _ => unreachable!(),
            }
        }
    }
}
