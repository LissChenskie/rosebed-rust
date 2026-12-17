//! Port of `src/render/screen/container.zig`.
//!
//! Shared layout, hit testing and drawing for every container screen.
//! `!void` becomes `()` because the mesh operations cannot fail in the Rust
//! port, and the `std.mem.Allocator` parameters are dropped because Rust owns
//! the buffers.

use rosebed_atlas::atlas::Atlas;
use rosebed_gl::Gl;
use rosebed_gui::gui::{self, Scaled};
use rosebed_inventory::inventory::{self, ItemStack};
use rosebed_render_core::mesh_builder::MeshBuilder;

pub const WIDTH: f32 = 176.0;
pub const HEIGHT: f32 = 166.0;
pub const SLOT_PITCH: f32 = 18.0;
const TEXTURE_SIZE: f32 = 256.0;

pub const LABEL_COLOR: [u8; 4] = [64, 64, 64, 255];
const HIGHLIGHT_COLOR: [u8; 4] = [255, 255, 255, 128];
const TOOLTIP_COLOR: [u8; 4] = [255, 255, 255, 255];
const TOOLTIP_BACKGROUND: [u8; 4] = [0, 0, 0, 192];
const TOOLTIP_OFFSET_X: f32 = 12.0;
const TOOLTIP_OFFSET_Y: f32 = -12.0;
const TOOLTIP_PADDING: f32 = 3.0;
const TOOLTIP_LINE_HEIGHT: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SlotKind {
    #[default]
    Inventory,
    CraftInput,
    CraftResult,
    Armor,
    FurnaceInput,
    FurnaceFuel,
    FurnaceOutput,
    Chest,
    Dispenser,
    Minecart,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub kind: SlotKind,
    pub index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
}

pub const PLAYER_SLOT_COUNT: usize = 36;

pub fn append_player_slots(out: &mut [Slot]) {
    let mut n: usize = 0;
    for row in 0..3 {
        for col in 0..9 {
            out[n] = Slot {
                x: 8.0 + col as f32 * SLOT_PITCH,
                y: 84.0 + row as f32 * SLOT_PITCH,
                index: 9 + row * 9 + col,
                ..Slot::default()
            };
            n += 1;
        }
    }
    for col in 0..9 {
        out[n] = Slot {
            x: 8.0 + col as f32 * SLOT_PITCH,
            y: 142.0,
            index: col,
            ..Slot::default()
        };
        n += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickRange {
    pub start: usize,
    pub end: usize,
    pub reverse: bool,
}

pub fn quick_range(slots: &[Slot], from: usize) -> QuickRange {
    let player_start = slots.len() - PLAYER_SLOT_COUNT;
    let hotbar_start = slots.len() - usize::from(inventory::hotbar_size);

    if from < player_start {
        let reverse = matches!(
            slots[from].kind,
            SlotKind::CraftResult
                | SlotKind::FurnaceOutput
                | SlotKind::Chest
                | SlotKind::Dispenser
                | SlotKind::Minecart
        );
        return QuickRange {
            start: player_start,
            end: slots.len(),
            reverse,
        };
    }

    if player_start > 0
        && matches!(
            slots[0].kind,
            SlotKind::Chest | SlotKind::Dispenser | SlotKind::Minecart
        )
    {
        return QuickRange {
            start: 0,
            end: player_start,
            reverse: false,
        };
    }

    if from < hotbar_start {
        return QuickRange {
            start: hotbar_start,
            end: slots.len(),
            reverse: false,
        };
    }
    QuickRange {
        start: player_start,
        end: hotbar_start,
        reverse: false,
    }
}

pub fn origin(res: Scaled, box_height: f32) -> [f32; 2] {
    [
        ((res.width - WIDTH) / 2.0).floor(),
        ((res.height - box_height) / 2.0).floor(),
    ]
}

pub fn slot_at(
    slots: &[Slot],
    mouse_x: f32,
    mouse_y: f32,
    res: Scaled,
    box_height: f32,
) -> Option<usize> {
    let org = origin(res, box_height);
    let gx = mouse_x / res.factor - org[0];
    let gy = mouse_y / res.factor - org[1];
    for (index, slot) in slots.iter().enumerate() {
        if gx >= slot.x - 1.0
            && gx < slot.x + gui::ICON_SIZE + 1.0
            && gy >= slot.y - 1.0
            && gy < slot.y + gui::ICON_SIZE + 1.0
        {
            return Some(index);
        }
    }
    None
}

pub fn is_outside(mouse_x: f32, mouse_y: f32, res: Scaled, box_height: f32) -> bool {
    let org = origin(res, box_height);
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    gx < org[0] || gy < org[1] || gx >= org[0] + WIDTH || gy >= org[1] + box_height
}

pub fn begin(gl: &mut dyn Gl) {
    gui::begin_overlay(gl);
}

pub fn end(gl: &mut dyn Gl) {
    gui::end_overlay(gl);
}

pub fn draw_veil(gl: &mut dyn Gl, ui: &gui::Ui) {
    let mut veil = MeshBuilder::default();
    gui::append_veil(&mut veil, ui.res);
    gui::draw_textured_mesh(gl, &veil, &ui.shader, &ui.textures.gui);
    veil.deinit();
}

pub fn draw_backdrop(gl: &mut dyn Gl, ui: &gui::Ui, texture: &Atlas) {
    let org = origin(ui.res, HEIGHT);

    draw_veil(gl, ui);

    let mut background = MeshBuilder::default();
    gui::append_rect(
        &mut background,
        org[0],
        org[1],
        WIDTH,
        HEIGHT,
        gui::pixel_uv(0.0, 0.0, WIDTH, HEIGHT, TEXTURE_SIZE, TEXTURE_SIZE),
        ui.res,
    );
    gui::draw_textured_mesh(gl, &background, &ui.shader, texture);
    background.deinit();
}

pub fn draw_contents(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    slots: &[Slot],
    stacks: &[Option<ItemStack>],
    labels: &[Label<'_>],
    held: Option<ItemStack>,
    box_height: f32,
) {
    assert_eq!(slots.len(), stacks.len());
    let org = origin(ui.res, box_height);

    let mut block_icons = MeshBuilder::default();
    let mut item_icons = MeshBuilder::default();
    let mut bars = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for (slot, maybe_stack) in slots.iter().zip(stacks) {
        let Some(stack) = maybe_stack else { continue };
        gui::append_stack_icon(
            &mut block_icons,
            &mut item_icons,
            &mut bars,
            &mut text,
            &ui.font,
            *stack,
            org[0] + slot.x,
            org[1] + slot.y,
            ui.res,
        );
    }

    gui::draw_textured_mesh(gl, &block_icons, &ui.shader, &ui.textures.terrain);
    gui::draw_textured_mesh(gl, &item_icons, &ui.shader, &ui.textures.items);
    gui::draw_color_mesh(gl, &bars, &ui.shader);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    let hovered = slot_at(slots, ui.mouse_x, ui.mouse_y, ui.res, box_height);

    let mut highlight = MeshBuilder::default();
    if let Some(index) = hovered {
        let slot = slots[index];
        gui::append_rect_color(
            &mut highlight,
            org[0] + slot.x,
            org[1] + slot.y,
            gui::ICON_SIZE,
            gui::ICON_SIZE,
            gui::OPAQUE_TEXEL,
            HIGHLIGHT_COLOR,
            ui.res,
        );
    }
    gui::draw_color_mesh(gl, &highlight, &ui.shader);

    let mut foreground = MeshBuilder::default();

    if let Some(stack) = held {
        let mut cursor_blocks = MeshBuilder::default();
        let mut cursor_items = MeshBuilder::default();
        let mut cursor_bars = MeshBuilder::default();
        let hx = ui.mouse_x / ui.res.factor - gui::ICON_SIZE / 2.0;
        let hy = ui.mouse_y / ui.res.factor - gui::ICON_SIZE / 2.0;
        gui::append_stack_icon(
            &mut cursor_blocks,
            &mut cursor_items,
            &mut cursor_bars,
            &mut foreground,
            &ui.font,
            stack,
            hx,
            hy,
            ui.res,
        );
        gui::draw_textured_mesh(gl, &cursor_blocks, &ui.shader, &ui.textures.terrain);
        gui::draw_textured_mesh(gl, &cursor_items, &ui.shader, &ui.textures.items);
        gui::draw_color_mesh(gl, &cursor_bars, &ui.shader);
        cursor_blocks.deinit();
        cursor_items.deinit();
        cursor_bars.deinit();
    }

    for label in labels {
        gui::append_text_no_shadow(
            &mut foreground,
            &ui.font,
            label.text.as_bytes(),
            org[0] + label.x,
            org[1] + label.y,
            LABEL_COLOR,
            ui.res,
        );
    }
    gui::draw_textured_mesh(gl, &foreground, &ui.shader, &ui.font);

    if held.is_some() {
        return;
    }
    let Some(hovered_index) = hovered else {
        return;
    };
    let Some(hovered_stack) = stacks[hovered_index] else {
        return;
    };
    let name = display_name(hovered_stack);
    draw_tooltip(gl, ui, &name);
}

/// `Stack.displayName` from `block.zig`: the block name for block ids, the
/// item name otherwise.
fn display_name(stack: ItemStack) -> String {
    match stack.id {
        inventory::Id::Block(id) => id.display_name((stack.meta & 0xF) as u8).to_string(),
        inventory::Id::Item(id) => id.display_name(stack.meta).to_string(),
    }
}

fn draw_tooltip(gl: &mut dyn Gl, ui: &gui::Ui, name: &str) {
    if name.is_empty() {
        return;
    }
    let x = ui.mouse_x / ui.res.factor + TOOLTIP_OFFSET_X;
    let y = ui.mouse_y / ui.res.factor + TOOLTIP_OFFSET_Y;
    let text_width: f32 = ui.font.string_width(name.as_bytes()) as f32;

    let mut background = MeshBuilder::default();
    gui::append_rect_color(
        &mut background,
        x - TOOLTIP_PADDING,
        y - TOOLTIP_PADDING,
        text_width + TOOLTIP_PADDING * 2.0,
        TOOLTIP_LINE_HEIGHT + TOOLTIP_PADDING * 2.0,
        gui::OPAQUE_TEXEL,
        TOOLTIP_BACKGROUND,
        ui.res,
    );
    gui::draw_color_mesh(gl, &background, &ui.shader);
    background.deinit();

    let mut text = MeshBuilder::default();
    gui::append_text_color(
        &mut text,
        &ui.font,
        name.as_bytes(),
        x,
        y,
        TOOLTIP_COLOR,
        ui.res,
    );
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);
    text.deinit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slots_hover_box_extends_one_pixel_past_the_icon_on_every_side() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let org = origin(res, HEIGHT);
        let mut slots: [Slot; PLAYER_SLOT_COUNT] = [Slot::default(); PLAYER_SLOT_COUNT];
        append_player_slots(&mut slots);
        let slot = slots[slots.len() - 9];
        let left = (org[0] + slot.x - 1.0) * res.factor;
        let top = (org[1] + slot.y - 1.0) * res.factor;

        assert_eq!(
            Some(slot.index),
            slot_at(&slots, left, top, res, HEIGHT).map(|index| slots[index].index)
        );
        assert_eq!(None, slot_at(&slots, left - res.factor, top, res, HEIGHT));
        assert_eq!(None, slot_at(&slots, left, top - res.factor, res, HEIGHT));
    }

    #[test]
    fn clicking_the_background_between_slots_hits_no_slot_but_is_not_outside() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let org = origin(res, HEIGHT);
        let mut slots: [Slot; PLAYER_SLOT_COUNT] = [Slot::default(); PLAYER_SLOT_COUNT];
        append_player_slots(&mut slots);
        let x = (org[0] + 4.0) * res.factor;
        let y = (org[1] + 4.0) * res.factor;

        assert_eq!(None, slot_at(&slots, x, y, res, HEIGHT));
        assert!(!is_outside(x, y, res, HEIGHT));
    }

    #[test]
    fn a_furnace_shift_click_walks_container_furnaces_slot_ranges() {
        use crate::furnace;

        let layout = furnace::slots();

        let output = quick_range(&layout, 2);
        assert_eq!(
            QuickRange {
                start: 3,
                end: 39,
                reverse: true
            },
            output
        );
        assert_eq!(
            QuickRange {
                start: 3,
                end: 39,
                reverse: false
            },
            quick_range(&layout, 0)
        );
        assert_eq!(
            QuickRange {
                start: 30,
                end: 39,
                reverse: false
            },
            quick_range(&layout, 3)
        );
        assert_eq!(
            QuickRange {
                start: 30,
                end: 39,
                reverse: false
            },
            quick_range(&layout, 29)
        );
        assert_eq!(
            QuickRange {
                start: 3,
                end: 30,
                reverse: false
            },
            quick_range(&layout, 30)
        );
        assert_eq!(
            QuickRange {
                start: 3,
                end: 30,
                reverse: false
            },
            quick_range(&layout, 38)
        );
    }

    #[test]
    fn a_chest_shift_click_moves_stacks_both_ways_unlike_the_other_containers() {
        use crate::chest;

        let mut buffer: [Slot; chest::MAX_SLOT_COUNT] = [Slot::default(); chest::MAX_SLOT_COUNT];

        let single = chest::slots(3, &mut buffer, SlotKind::Chest);
        assert_eq!(
            QuickRange {
                start: 27,
                end: 63,
                reverse: true
            },
            quick_range(single, 0)
        );
        assert_eq!(
            QuickRange {
                start: 0,
                end: 27,
                reverse: false
            },
            quick_range(single, 27)
        );
        assert_eq!(
            QuickRange {
                start: 0,
                end: 27,
                reverse: false
            },
            quick_range(single, 62)
        );

        let mut wide: [Slot; chest::MAX_SLOT_COUNT] = [Slot::default(); chest::MAX_SLOT_COUNT];
        let double = chest::slots(6, &mut wide, SlotKind::Chest);
        assert_eq!(
            QuickRange {
                start: 54,
                end: 90,
                reverse: true
            },
            quick_range(double, 53)
        );
        assert_eq!(
            QuickRange {
                start: 0,
                end: 54,
                reverse: false
            },
            quick_range(double, 54)
        );
    }
}
