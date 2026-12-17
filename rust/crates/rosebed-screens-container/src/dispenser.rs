//! Port of `src/render/screen/dispenser.zig`.
//!
//! The dispenser screen. `!void` becomes `()` because the mesh operations
//! cannot fail.

use rosebed_gl::Gl;
use rosebed_gui::gui;
use rosebed_inventory::inventory::{Inventory, ItemStack};
use rosebed_tiles::dispenser;

use crate::container;
use crate::stacks::from_tile_stack;

const GRID_X: f32 = 62.0;
const GRID_Y: f32 = 17.0;

const DISPENSER_LABEL_X: f32 = 60.0;
const DISPENSER_LABEL_Y: f32 = 6.0;
const INVENTORY_LABEL_X: f32 = 8.0;
const INVENTORY_LABEL_Y: f32 = container::HEIGHT - 96.0 + 2.0;

pub const SLOT_COUNT: usize = dispenser::slot_count + container::PLAYER_SLOT_COUNT;

pub fn slots() -> [container::Slot; SLOT_COUNT] {
    let mut result: [container::Slot; SLOT_COUNT] = [container::Slot::default(); SLOT_COUNT];
    for row in 0..dispenser::rows {
        for col in 0..dispenser::rows {
            result[col + row * dispenser::rows] = container::Slot {
                x: GRID_X + col as f32 * container::SLOT_PITCH,
                y: GRID_Y + row as f32 * container::SLOT_PITCH,
                kind: container::SlotKind::Dispenser,
                index: col + row * dispenser::rows,
            };
        }
    }
    container::append_player_slots(&mut result[dispenser::slot_count..]);
    result
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    inventory: &Inventory,
    state: &dispenser::Dispenser,
    held: Option<ItemStack>,
) {
    container::begin(gl);
    container::draw_backdrop(gl, ui, &ui.textures.trap);

    let layout = slots();
    let mut stacks: [Option<ItemStack>; SLOT_COUNT] = [None; SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::Dispenser => state.items[slot.index].map(from_tile_stack),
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
                text: "Dispenser",
                x: DISPENSER_LABEL_X,
                y: DISPENSER_LABEL_Y,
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
    fn the_nine_dispenser_slots_sit_where_container_dispenser_puts_them() {
        let layout = slots();

        assert_eq!(45, layout.len());
        assert_eq!(container::SlotKind::Dispenser, layout[0].kind);
        assert_eq!(62.0, layout[0].x);
        assert_eq!(17.0, layout[0].y);

        assert_eq!(98.0, layout[2].x);
        assert_eq!(17.0, layout[2].y);
        assert_eq!(8, layout[8].index);
        assert_eq!(98.0, layout[8].x);
        assert_eq!(53.0, layout[8].y);
    }

    #[test]
    fn the_dispenser_screens_slots_line_up_with_the_protocol_window_slot_for_slot() {
        // The window is built on rosebed-window's own stack type, so the nine
        // dispenser slots are mirrored into a plain buffer of that type.
        let mut trap: [Option<window::world::Stack>; dispenser::slot_count] =
            [None; dispenser::slot_count];
        let mut player = window::inventory::Inventory::default();

        let mut window = Window::default();
        window.add_store(&mut trap, Kind::Chest);
        window.add_player(&mut player);

        let screen = slots();
        assert_eq!(screen.len(), window.count);
        for (index, slot) in screen.iter().enumerate() {
            let expected: *mut Option<window::world::Stack> = match slot.kind {
                container::SlotKind::Dispenser => &raw mut trap[slot.index],
                container::SlotKind::Inventory => &raw mut player.slots[slot.index],
                _ => unreachable!(),
            };
            assert_eq!(expected, window.slots[index].stack.unwrap());
        }
    }
}
