//! Port of `src/render/screen/inventory.zig`.
//!
//! The player's inventory screen: crafting grid, armor column and the
//! rotating player preview. `!void` becomes `()` because the mesh operations
//! cannot fail.

use rosebed_core::math::Mat4;
use rosebed_gl::constants::{DEPTH_BUFFER_BIT, DEPTH_TEST};
use rosebed_gl::Gl;
use rosebed_gui::gui::{self, Scaled};
use rosebed_inventory::crafting;
use rosebed_inventory::inventory::{self, Id, Inventory, ItemStack};
use rosebed_mob_model::mob_model;
use rosebed_render_core::item_lighting;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::container;

pub const GRID_SIZE: u8 = crafting::player_grid_size;
const ARMOR_SIZE: usize = inventory::armor_size;

const LABEL_X: f32 = 86.0;
const LABEL_Y: f32 = 16.0;

const PREVIEW_ANCHOR_X: f32 = 51.0;
const PREVIEW_ANCHOR_Y: f32 = 75.0;
const PREVIEW_PITCH_ANCHOR_Y: f32 = 50.0;
const PREVIEW_TRACKING_DIVISOR: f32 = 40.0;
const PREVIEW_PIXELS_PER_METER: f32 = 30.0;
const PREVIEW_DEPTH_SCALE: f32 = 0.5;

const CRAFT_GRID_X: f32 = 88.0;
const CRAFT_GRID_Y: f32 = 26.0;
const CRAFT_RESULT_X: f32 = 144.0;
const CRAFT_RESULT_Y: f32 = 36.0;
const ARMOR_X: f32 = 8.0;
const ARMOR_Y: f32 = 8.0;

pub const SLOT_COUNT: usize =
    1 + GRID_SIZE as usize * GRID_SIZE as usize + ARMOR_SIZE + container::PLAYER_SLOT_COUNT;

pub fn slots() -> [container::Slot; SLOT_COUNT] {
    let mut result: [container::Slot; SLOT_COUNT] = [container::Slot::default(); SLOT_COUNT];
    let mut n: usize = 0;
    result[n] = container::Slot {
        x: CRAFT_RESULT_X,
        y: CRAFT_RESULT_Y,
        kind: container::SlotKind::CraftResult,
        index: 0,
    };
    n += 1;
    for row in 0..GRID_SIZE as usize {
        for col in 0..GRID_SIZE as usize {
            result[n] = container::Slot {
                x: CRAFT_GRID_X + col as f32 * container::SLOT_PITCH,
                y: CRAFT_GRID_Y + row as f32 * container::SLOT_PITCH,
                kind: container::SlotKind::CraftInput,
                index: col + row * GRID_SIZE as usize,
            };
            n += 1;
        }
    }
    for piece in 0..ARMOR_SIZE {
        result[n] = container::Slot {
            x: ARMOR_X,
            y: ARMOR_Y + piece as f32 * container::SLOT_PITCH,
            kind: container::SlotKind::Armor,
            index: piece,
        };
        n += 1;
    }
    container::append_player_slots(&mut result[n..]);
    result
}

#[allow(clippy::too_many_arguments)]
fn append_player_preview(
    mesh: &mut MeshBuilder,
    model: mob_model::Model,
    visible: &[bool],
    anchor_x: f32,
    anchor_y: f32,
    dx: f32,
    dy: f32,
    res: Scaled,
) {
    let body_yaw =
        (dx / PREVIEW_TRACKING_DIVISOR).atan() * (20.0 * std::f32::consts::PI / 180.0);
    let head_yaw =
        (dx / PREVIEW_TRACKING_DIVISOR).atan() * (40.0 * std::f32::consts::PI / 180.0);
    let pitch = -(dy / PREVIEW_TRACKING_DIVISOR).atan() * (20.0 * std::f32::consts::PI / 180.0);

    let lit = item_lighting::Lit {
        orient: item_lighting::orient_of(
            Mat4::rotation_y(std::f32::consts::PI / 2.0).mul(Mat4::rotation_x(pitch)),
        ),
        ..item_lighting::Lit::default()
    };

    let start = mesh.vertices.len();
    for (i, part) in model.parts.iter().enumerate() {
        if !visible[i] {
            continue;
        }
        let mut p = *part;
        let mut yaw = body_yaw;
        if i == model.head_index {
            yaw = head_yaw;
            p.rotate_x = pitch;
        }
        mob_model::append_part(
            mesh,
            p,
            model.texture_width,
            model.texture_height,
            mob_model::Pose {
                position: [0.0, 0.0, 0.0],
                yaw,
                lift: mob_model::LIVING_LIFT,
                ..mob_model::Pose::default()
            },
            lit,
        );
    }

    for v in &mut mesh.vertices[start..] {
        let screen_x = anchor_x + v.x * PREVIEW_PIXELS_PER_METER;
        let screen_y = anchor_y - v.y * PREVIEW_PIXELS_PER_METER;
        let ndc = gui::to_ndc(screen_x, screen_y, res);
        v.x = ndc[0];
        v.y = ndc[1];
        v.z = -v.z * PREVIEW_DEPTH_SCALE;
    }
}

fn worn_armor(stack: Option<ItemStack>) -> Option<rosebed_item::item::Armor> {
    let worn = stack?;
    match worn.id {
        Id::Item(id) => id.armor(),
        Id::Block(_) => None,
    }
}

// PORT-STUB: `rosebed-mob-model` mirrors `world.item.ArmorSlot` as its own
// enum (it does not depend on `rosebed-item`), so the two four-variant enums
// are mapped here.
fn armor_slot(slot: rosebed_item::item::ArmorSlot) -> mob_model::ArmorSlot {
    use rosebed_item::item::ArmorSlot;
    match slot {
        ArmorSlot::Helmet => mob_model::ArmorSlot::Helmet,
        ArmorSlot::Chestplate => mob_model::ArmorSlot::Chestplate,
        ArmorSlot::Leggings => mob_model::ArmorSlot::Leggings,
        ArmorSlot::Boots => mob_model::ArmorSlot::Boots,
    }
}

fn draw_preview(gl: &mut dyn Gl, ui: &gui::Ui, player_model: mob_model::Model, inventory: &Inventory) {
    let org = container::origin(ui.res, container::HEIGHT);

    let anchor = [org[0] + PREVIEW_ANCHOR_X, org[1] + PREVIEW_ANCHOR_Y];
    let dx = anchor[0] - ui.mouse_x / ui.res.factor;
    let dy = (anchor[1] - PREVIEW_PITCH_ANCHOR_Y) - ui.mouse_y / ui.res.factor;

    gl.clear(DEPTH_BUFFER_BIT);
    gl.enable(DEPTH_TEST);

    let mut preview = MeshBuilder::default();
    let all_visible: [bool; mob_model::BIPED_PART_COUNT] = [true; mob_model::BIPED_PART_COUNT];
    append_player_preview(
        &mut preview,
        player_model,
        &all_visible,
        anchor[0],
        anchor[1],
        dx,
        dy,
        ui.res,
    );
    gui::draw_textured_mesh(gl, &preview, &ui.shader, &ui.textures.char);
    preview.deinit();

    for stack in inventory.armor {
        let Some(piece) = worn_armor(stack) else { continue };
        let layer = mob_model::biped_armor(armor_slot(piece.slot));

        let mut worn = MeshBuilder::default();
        append_player_preview(
            &mut worn,
            layer.model,
            &layer.visible,
            anchor[0],
            anchor[1],
            dx,
            dy,
            ui.res,
        );
        gui::draw_textured_mesh(
            gl,
            &worn,
            &ui.shader,
            &ui.textures.armor(piece.material, layer.second_texture),
        );
        worn.deinit();
    }

    gl.disable(DEPTH_TEST);
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    player_model: mob_model::Model,
    inventory: &Inventory,
    crafting_grid: [Option<ItemStack>; GRID_SIZE as usize * GRID_SIZE as usize],
    held: Option<ItemStack>,
) {
    container::begin(gl);
    container::draw_backdrop(gl, ui, &ui.textures.inventory);
    draw_preview(gl, ui, player_model, inventory);

    let craft_result = crafting::find_match(&crafting_grid, GRID_SIZE);
    let layout = slots();
    let mut stacks: [Option<ItemStack>; SLOT_COUNT] = [None; SLOT_COUNT];
    for (slot, stack) in layout.iter().zip(stacks.iter_mut()) {
        *stack = match slot.kind {
            container::SlotKind::Inventory => inventory.slots[slot.index],
            container::SlotKind::CraftInput => crafting_grid[slot.index],
            container::SlotKind::CraftResult => craft_result,
            container::SlotKind::Armor => inventory.armor[slot.index],
            _ => unreachable!(),
        };
    }

    container::draw_contents(
        gl,
        ui,
        &layout,
        &stacks,
        &[container::Label {
            text: "Crafting",
            x: LABEL_X,
            y: LABEL_Y,
        }],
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
    fn the_armour_column_sits_where_container_player_puts_it_helmet_at_the_top() {
        let layout = slots();
        let mut found: usize = 0;
        for slot in layout {
            if slot.kind != container::SlotKind::Armor {
                continue;
            }
            assert_eq!(8.0, slot.x);
            assert_eq!(8.0 + slot.index as f32 * container::SLOT_PITCH, slot.y);
            found += 1;
        }
        assert_eq!(ARMOR_SIZE, found);
        assert_eq!(inventory::ArmorSlot::Helmet as usize, layout[5].index);
    }

    #[test]
    fn the_inventory_screens_slots_line_up_with_the_protocol_window_slot_for_slot() {
        let mut grid: [Option<window::world::Stack>; window::CRAFTING_GRID] =
            [None; window::CRAFTING_GRID];
        let mut player = window::inventory::Inventory::default();

        let mut window = Window::default();
        window.add_grid(&mut grid, window::CRAFTING_SIDE);
        for piece in 0..inventory::armor_size {
            window.add(window::Slot {
                stack: Some(&mut player.armor[piece] as *mut _),
                kind: Kind::Armor,
                armor: Some(window::world::item::ArmorSlot::from_backing_int(piece as u8)),
            });
        }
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
                container::SlotKind::Armor => {
                    assert_eq!(
                        &raw mut player.armor[slot.index],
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
