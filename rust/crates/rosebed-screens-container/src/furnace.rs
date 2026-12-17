//! Port of `src/render/screen/furnace.zig`.
//!
//! The furnace screen with its flame and progress-arrow overlays. `!void`
//! becomes `()` because the mesh operations cannot fail.

use rosebed_gl::Gl;
use rosebed_gui::gui::{self, Scaled};
use rosebed_inventory::inventory::{Inventory, ItemStack};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_tiles::furnace;

use crate::container;
use crate::stacks::from_tile_stack;

const TEXTURE_SIZE: f32 = 256.0;

const INPUT_X: f32 = 56.0;
const INPUT_Y: f32 = 17.0;
const FUEL_X: f32 = 56.0;
const FUEL_Y: f32 = 53.0;
const OUTPUT_X: f32 = 116.0;
const OUTPUT_Y: f32 = 35.0;

const FURNACE_LABEL_X: f32 = 60.0;
const FURNACE_LABEL_Y: f32 = 6.0;
const INVENTORY_LABEL_X: f32 = 8.0;
const INVENTORY_LABEL_Y: f32 = container::HEIGHT - 96.0 + 2.0;

const FLAME_X: f32 = 56.0;
const FLAME_Y: f32 = 36.0;
const FLAME_WIDTH: f32 = 14.0;
const FLAME_SPAN: i32 = 12;
const ARROW_X: f32 = 79.0;
const ARROW_Y: f32 = 34.0;
const ARROW_HEIGHT: f32 = 16.0;
const ARROW_SPAN: i32 = 24;
const OVERLAY_U: f32 = 176.0;
const ARROW_V: f32 = 14.0;

pub const SLOT_COUNT: usize = furnace::slot_count + container::PLAYER_SLOT_COUNT;

pub fn slots() -> [container::Slot; SLOT_COUNT] {
    let mut result: [container::Slot; SLOT_COUNT] = [container::Slot::default(); SLOT_COUNT];
    result[0] = container::Slot {
        x: INPUT_X,
        y: INPUT_Y,
        kind: container::SlotKind::FurnaceInput,
        index: 0,
    };
    result[1] = container::Slot {
        x: FUEL_X,
        y: FUEL_Y,
        kind: container::SlotKind::FurnaceFuel,
        index: 1,
    };
    result[2] = container::Slot {
        x: OUTPUT_X,
        y: OUTPUT_Y,
        kind: container::SlotKind::FurnaceOutput,
        index: 2,
    };
    container::append_player_slots(&mut result[furnace::slot_count..]);
    result
}

fn append_progress(
    mesh: &mut MeshBuilder,
    res: Scaled,
    org: [f32; 2],
    state: &mut furnace::Furnace,
) {
    if state.is_burning() {
        let lit: f32 = state.burn_time_remaining_scaled(FLAME_SPAN) as f32;
        gui::append_rect(
            mesh,
            org[0] + FLAME_X,
            org[1] + FLAME_Y + 12.0 - lit,
            FLAME_WIDTH,
            lit + 2.0,
            gui::pixel_uv(
                OVERLAY_U,
                12.0 - lit,
                FLAME_WIDTH,
                lit + 2.0,
                TEXTURE_SIZE,
                TEXTURE_SIZE,
            ),
            res,
        );
    }

    let cooked: f32 = state.cook_progress_scaled(ARROW_SPAN) as f32;
    if cooked <= 0.0 {
        return;
    }
    gui::append_rect(
        mesh,
        org[0] + ARROW_X,
        org[1] + ARROW_Y,
        cooked + 1.0,
        ARROW_HEIGHT,
        gui::pixel_uv(
            OVERLAY_U,
            ARROW_V,
            cooked + 1.0,
            ARROW_HEIGHT,
            TEXTURE_SIZE,
            TEXTURE_SIZE,
        ),
        res,
    );
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    inventory: &Inventory,
    mut state: furnace::Furnace,
    held: Option<ItemStack>,
) {
    container::begin(gl);
    container::draw_backdrop(gl, ui, &ui.textures.furnace);

    let mut overlay = MeshBuilder::default();
    append_progress(
        &mut overlay,
        ui.res,
        container::origin(ui.res, container::HEIGHT),
        &mut state,
    );
    gui::draw_textured_mesh(gl, &overlay, &ui.shader, &ui.textures.furnace);
    overlay.deinit();

    let layout = slots();
    let mut stacks: [Option<ItemStack>; SLOT_COUNT] = [None; SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::FurnaceInput => state.input.map(from_tile_stack),
            container::SlotKind::FurnaceFuel => state.fuel.map(from_tile_stack),
            container::SlotKind::FurnaceOutput => state.output.map(from_tile_stack),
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
                text: "Furnace",
                x: FURNACE_LABEL_X,
                y: FURNACE_LABEL_Y,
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
    fn the_three_furnace_slots_sit_where_container_furnace_puts_them() {
        let layout = slots();
        assert_eq!(container::SlotKind::FurnaceInput, layout[0].kind);
        assert_eq!(56.0, layout[0].x);
        assert_eq!(17.0, layout[0].y);
        assert_eq!(container::SlotKind::FurnaceFuel, layout[1].kind);
        assert_eq!(53.0, layout[1].y);
        assert_eq!(container::SlotKind::FurnaceOutput, layout[2].kind);
        assert_eq!(116.0, layout[2].x);
        assert_eq!(35.0, layout[2].y);
    }

    #[test]
    fn the_furnace_screens_slots_line_up_with_the_protocol_window_slot_for_slot() {
        // The window is built on rosebed-window's own stack type, so the
        // furnace's three slots are mirrored into a plain buffer of that type.
        let mut fire: [Option<window::world::Stack>; furnace::slot_count] =
            [None; furnace::slot_count];
        let mut player = window::inventory::Inventory::default();

        let mut window = Window::default();
        window.add(window::Slot {
            stack: Some(&mut fire[0] as *mut _),
            ..window::Slot::default()
        });
        window.add(window::Slot {
            stack: Some(&mut fire[1] as *mut _),
            ..window::Slot::default()
        });
        window.add(window::Slot {
            stack: Some(&mut fire[2] as *mut _),
            kind: Kind::Output,
            ..window::Slot::default()
        });
        window.store_count = window.count;
        window.add_player(&mut player);

        let screen = slots();
        assert_eq!(screen.len(), window.count);
        for (index, slot) in screen.iter().enumerate() {
            let expected: *mut Option<window::world::Stack> = match slot.kind {
                container::SlotKind::FurnaceInput => &raw mut fire[0],
                container::SlotKind::FurnaceFuel => &raw mut fire[1],
                container::SlotKind::FurnaceOutput => &raw mut fire[2],
                container::SlotKind::Inventory => &raw mut player.slots[slot.index],
                _ => unreachable!(),
            };
            assert_eq!(expected, window.slots[index].stack.unwrap());
        }
        assert_eq!(Kind::Output, window.slots[2].kind);
    }
}
