//! Port of `src/render/screen/dispenser.zig`.
//!
//! The dispenser screen. `!void` becomes `()` because the shim mesh
//! operations cannot fail.

use crate::container;
use crate::shim::game;
use crate::shim::gui;
use crate::shim::world;

const GRID_X: f32 = 62.0;
const GRID_Y: f32 = 17.0;

const DISPENSER_LABEL_X: f32 = 60.0;
const DISPENSER_LABEL_Y: f32 = 6.0;
const INVENTORY_LABEL_X: f32 = 8.0;
const INVENTORY_LABEL_Y: f32 = container::HEIGHT - 96.0 + 2.0;

pub const SLOT_COUNT: usize = world::dispenser::SLOT_COUNT + container::PLAYER_SLOT_COUNT;

pub fn slots() -> [container::Slot; SLOT_COUNT] {
    let mut result: [container::Slot; SLOT_COUNT] = [container::Slot::default(); SLOT_COUNT];
    for row in 0..world::dispenser::ROWS {
        for col in 0..world::dispenser::ROWS {
            result[col + row * world::dispenser::ROWS] = container::Slot {
                x: GRID_X + col as f32 * container::SLOT_PITCH,
                y: GRID_Y + row as f32 * container::SLOT_PITCH,
                kind: container::SlotKind::Dispenser,
                index: col + row * world::dispenser::ROWS,
            };
        }
    }
    container::append_player_slots(&mut result[world::dispenser::SLOT_COUNT..]);
    result
}

pub fn draw(
    ui: &gui::Ui,
    inventory: &game::Inventory,
    state: &world::dispenser::Dispenser,
    held: Option<game::ItemStack>,
) {
    container::begin();
    container::draw_backdrop(ui, &ui.textures.trap);

    let layout = slots();
    let mut stacks: [Option<game::ItemStack>; SLOT_COUNT] = [None; SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::Dispenser => state.items[slot.index],
            _ => unreachable!(),
        };
    }

    container::draw_contents(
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
    container::end();
}

#[cfg(test)]
mod tests {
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
        let mut trap = world::dispenser::Dispenser::default();
        let mut player = game::Inventory::default();

        let mut window = game::Window::default();
        window.add_store(&mut trap.items, game::Kind::Chest);
        window.add_player(&mut player);

        let screen = slots();
        assert_eq!(screen.len(), window.count);
        for (index, slot) in screen.iter().enumerate() {
            let expected: *mut Option<world::Stack> = match slot.kind {
                container::SlotKind::Dispenser => &raw mut trap.items[slot.index],
                container::SlotKind::Inventory => &raw mut player.slots[slot.index],
                _ => unreachable!(),
            };
            assert_eq!(expected, window.slots[index].stack.unwrap());
        }
    }
}
