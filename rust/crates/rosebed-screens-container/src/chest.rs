//! Port of `src/render/screen/chest.zig`.
//!
//! The chest screen, including the large-chest variant and the minecart
//! cargo variant. `!void` becomes `()` because the shim mesh operations
//! cannot fail.

use crate::container;
use crate::shim::game;
use crate::shim::gui;
use crate::shim::mesh_builder::MeshBuilder;
use crate::shim::world;

const TEXTURE_SIZE: f32 = 256.0;

const CHEST_LABEL_X: f32 = 8.0;
const CHEST_LABEL_Y: f32 = 6.0;
const INVENTORY_LABEL_X: f32 = 8.0;

const PLAYER_ROWS_V: f32 = 126.0;
const PLAYER_ROWS_HEIGHT: f32 = 96.0;

pub const MAX_ROWS: u8 = 6;
pub const MAX_SLOT_COUNT: usize = MAX_ROWS as usize * 9 + container::PLAYER_SLOT_COUNT;

pub fn slot_count(rows: u8) -> usize {
    rows as usize * 9 + container::PLAYER_SLOT_COUNT
}

pub fn height(rows: u8) -> f32 {
    114.0 + rows as f32 * container::SLOT_PITCH
}

pub fn slots(
    rows: u8,
    out: &mut [container::Slot; MAX_SLOT_COUNT],
    kind: container::SlotKind,
) -> &[container::Slot] {
    let shift = (rows as f32 - 4.0) * container::SLOT_PITCH;
    let mut n: usize = 0;

    for row in 0..rows as usize {
        for col in 0..9 {
            out[n] = container::Slot {
                x: 8.0 + col as f32 * container::SLOT_PITCH,
                y: 18.0 + row as f32 * container::SLOT_PITCH,
                kind,
                index: col + row * 9,
            };
            n += 1;
        }
    }

    for row in 0..3 {
        for col in 0..9 {
            out[n] = container::Slot {
                x: 8.0 + col as f32 * container::SLOT_PITCH,
                y: 103.0 + row as f32 * container::SLOT_PITCH + shift,
                index: 9 + row * 9 + col,
                ..container::Slot::default()
            };
            n += 1;
        }
    }

    for col in 0..9 {
        out[n] = container::Slot {
            x: 8.0 + col as f32 * container::SLOT_PITCH,
            y: 161.0 + shift,
            index: col,
            ..container::Slot::default()
        };
        n += 1;
    }

    &out[0..n]
}

fn draw_backdrop(ui: &gui::Ui, rows: u8) {
    let org = container::origin(ui.res, height(rows));
    let upper = rows as f32 * container::SLOT_PITCH + 17.0;

    container::draw_veil(ui);

    let mut background = MeshBuilder::default();
    gui::append_rect(
        &mut background,
        org[0],
        org[1],
        container::WIDTH,
        upper,
        gui::pixel_uv(
            0.0,
            0.0,
            container::WIDTH,
            upper,
            TEXTURE_SIZE,
            TEXTURE_SIZE,
        ),
        ui.res,
    );
    gui::append_rect(
        &mut background,
        org[0],
        org[1] + upper,
        container::WIDTH,
        PLAYER_ROWS_HEIGHT,
        gui::pixel_uv(
            0.0,
            PLAYER_ROWS_V,
            container::WIDTH,
            PLAYER_ROWS_HEIGHT,
            TEXTURE_SIZE,
            TEXTURE_SIZE,
        ),
        ui.res,
    );
    gui::draw_textured_mesh(&background, ui.shader, &ui.textures.container);
    background.deinit();
}

pub fn draw(
    ui: &gui::Ui,
    inventory: &game::Inventory,
    upper: &world::chest::Chest,
    lower: Option<&world::chest::Chest>,
    held: Option<game::ItemStack>,
) {
    let rows: u8 = if lower.is_none() {
        world::chest::ROWS
    } else {
        world::chest::ROWS * 2
    };

    container::begin();
    draw_backdrop(ui, rows);

    let mut buffer: [container::Slot; MAX_SLOT_COUNT] = [container::Slot::default(); MAX_SLOT_COUNT];
    let layout = slots(rows, &mut buffer, container::SlotKind::Chest);

    let mut stacks: [Option<game::ItemStack>; MAX_SLOT_COUNT] = [None; MAX_SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::Chest => {
                if slot.index < world::chest::SLOT_COUNT {
                    upper.items[slot.index]
                } else {
                    lower.unwrap().items[slot.index - world::chest::SLOT_COUNT]
                }
            }
            _ => unreachable!(),
        };
    }

    container::draw_contents(
        ui,
        layout,
        &stacks[0..layout.len()],
        &[
            container::Label {
                text: if lower.is_none() {
                    "Chest"
                } else {
                    "Large chest"
                },
                x: CHEST_LABEL_X,
                y: CHEST_LABEL_Y,
            },
            container::Label {
                text: "Inventory",
                x: INVENTORY_LABEL_X,
                y: height(rows) - 96.0 + 2.0,
            },
        ],
        held,
        height(rows),
    );
    container::end();
}

pub fn draw_cargo(
    ui: &gui::Ui,
    inventory: &game::Inventory,
    cargo: &[Option<world::Stack>],
    title: &str,
    held: Option<game::ItemStack>,
) {
    let rows: u8 = world::chest::ROWS;

    container::begin();
    draw_backdrop(ui, rows);

    let mut buffer: [container::Slot; MAX_SLOT_COUNT] = [container::Slot::default(); MAX_SLOT_COUNT];
    let layout = slots(rows, &mut buffer, container::SlotKind::Minecart);

    let mut stacks: [Option<game::ItemStack>; MAX_SLOT_COUNT] = [None; MAX_SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::Minecart => cargo[slot.index],
            _ => unreachable!(),
        };
    }

    container::draw_contents(
        ui,
        layout,
        &stacks[0..layout.len()],
        &[
            container::Label {
                text: title,
                x: CHEST_LABEL_X,
                y: CHEST_LABEL_Y,
            },
            container::Label {
                text: "Inventory",
                x: INVENTORY_LABEL_X,
                y: height(rows) - 96.0 + 2.0,
            },
        ],
        held,
        height(rows),
    );
    container::end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chest_rows_sit_where_container_chest_puts_them() {
        let mut buffer: [container::Slot; MAX_SLOT_COUNT] =
            [container::Slot::default(); MAX_SLOT_COUNT];
        let layout = slots(3, &mut buffer, container::SlotKind::Chest);

        assert_eq!(slot_count(3), layout.len());
        assert_eq!(container::SlotKind::Chest, layout[0].kind);
        assert_eq!(8.0, layout[0].x);
        assert_eq!(18.0, layout[0].y);
        assert_eq!(26, layout[26].index);
        assert_eq!(54.0, layout[26].y);
    }

    #[test]
    fn the_players_own_slots_follow_the_chests_one_pixel_below_the_furnaces() {
        let mut buffer: [container::Slot; MAX_SLOT_COUNT] =
            [container::Slot::default(); MAX_SLOT_COUNT];
        let layout = slots(3, &mut buffer, container::SlotKind::Chest);

        let first_player = layout[27];
        assert_eq!(container::SlotKind::Inventory, first_player.kind);
        assert_eq!(9, first_player.index);
        assert_eq!(85.0, first_player.y);

        let hotbar = layout[layout.len() - 9];
        assert_eq!(0, hotbar.index);
        assert_eq!(143.0, hotbar.y);
    }

    #[test]
    fn the_chest_screens_slots_line_up_with_the_protocol_window_slot_for_slot() {
        for rows in [1u8, 3, MAX_ROWS] {
            let mut layout: [container::Slot; MAX_SLOT_COUNT] =
                [container::Slot::default(); MAX_SLOT_COUNT];
            let screen = slots(rows, &mut layout, container::SlotKind::Chest);

            let mut cargo: [Option<world::Stack>; MAX_ROWS as usize * 9] =
                [None; MAX_ROWS as usize * 9];
            let mut inventory = game::Inventory::default();

            let mut window = game::Window::default();
            window.add_store(&mut cargo[0..rows as usize * 9], game::Kind::Chest);
            window.add_player(&mut inventory);

            assert_eq!(screen.len(), window.count);
            for (index, slot) in screen.iter().enumerate() {
                let expected: *mut Option<world::Stack> = match slot.kind {
                    container::SlotKind::Chest => &raw mut cargo[slot.index],
                    container::SlotKind::Inventory => &raw mut inventory.slots[slot.index],
                    _ => unreachable!(),
                };
                assert_eq!(expected, window.slots[index].stack.unwrap());
            }
        }
    }
}
