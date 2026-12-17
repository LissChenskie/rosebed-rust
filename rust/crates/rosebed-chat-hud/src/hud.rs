//! Port of `src/render/hud.zig`.
//!
//! The in-game HUD: hotbar chrome and selection highlight, crosshair, hearts
//! (with armour, damage flash and low-health jitter), air bubbles, hotbar
//! stack icons and the sleep veil. The GL bindings are the real `rosebed-gl`
//! crate, `MeshBuilder` is the real `rosebed-render-core` port and
//! `JavaRandom` is the real `rosebed-core` port; `gui` is the real
//! `rosebed-gui` port, `inventory`/`player` are the real `rosebed-inventory`
//! and `rosebed-player` ports.

use rosebed_core::world::JavaRandom;
use rosebed_gl::constants as gl;
use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::game_shim as game;
use crate::gui_shim::{self as gui, Ui};

const HOTBAR_WIDTH: f32 = 182.0;
pub const HOTBAR_HEIGHT: f32 = 22.0;
const HIGHLIGHT_WIDTH: f32 = 24.0;
const HIGHLIGHT_HEIGHT: f32 = 22.0;
const SLOT_PITCH: f32 = 20.0;
const CROSSHAIR_SIZE: f32 = 16.0;

const HEART_COUNT: usize = 10;
const HEART_SIZE: f32 = 9.0;
const HEART_PITCH: f32 = 8.0;
const HEART_ROW_OFFSET: f32 = 32.0;
const HEART_CONTAINER_U: f32 = 16.0;
const HEART_BLINK_U: f32 = 25.0;
const HEART_FULL_U: f32 = 52.0;
const HEART_HALF_U: f32 = 61.0;
const HEART_FLASH_FULL_U: f32 = 70.0;
const HEART_FLASH_HALF_U: f32 = 79.0;

const SLEEP_VEIL_COLOR: [u8; 3] = [16, 16, 32];
const SLEEP_VEIL_ALPHA: f32 = 220.0;

const BLINK_PERIOD: i32 = 3;
const BLINK_HOLD_TICKS: i32 = 10;
const LOW_HEALTH: i32 = 4;
const JITTER_SEED: i32 = 312871;

const ARMOR_ROW_V: f32 = 9.0;
const ARMOR_EMPTY_U: f32 = 16.0;
const ARMOR_HALF_U: f32 = 25.0;
const ARMOR_FULL_U: f32 = 34.0;

const BUBBLE_ROW_V: f32 = 18.0;
const BUBBLE_FULL_U: f32 = 16.0;
const BUBBLE_POPPING_U: f32 = 25.0;
const BUBBLE_PITCH: f32 = 8.0;

fn append_icon(mesh: &mut MeshBuilder, ui: Ui, u: f32, v: f32, x: f32, y: f32) {
    gui::append_rect(
        mesh,
        x,
        y,
        HEART_SIZE,
        HEART_SIZE,
        gui::pixel_uv(
            u,
            v,
            HEART_SIZE,
            HEART_SIZE,
            gui::GUI_TEXTURE_SIZE,
            gui::GUI_TEXTURE_SIZE,
        ),
        ui.res,
    );
}

/// `hud.blinking`: after a hit, the hearts blink in three-tick stripes once
/// the hurt resistance is past its hold.
pub fn blinking(hurt_resistance: i32) -> bool {
    if hurt_resistance < BLINK_HOLD_TICKS {
        return false;
    }
    (hurt_resistance / BLINK_PERIOD) % 2 == 1
}

pub struct AirBubbles {
    pub full: i32,
    pub popping: i32,
}

/// `hud.airBubbles`: how many air bubbles are full and how many are popping.
pub fn air_bubbles(air: i32) -> AirBubbles {
    let full: i32 = ((f64::from(air - 2) * 10.0 / 300.0).ceil()) as i32;
    let total: i32 = ((f64::from(air) * 10.0 / 300.0).ceil()) as i32;
    AirBubbles {
        full,
        popping: total - full,
    }
}

/// `hud.hotbarSlotAt`: which hotbar slot a GUI-space point hits, if any.
pub fn hotbar_slot_at(gx: f32, gy: f32, res: gui::Scaled) -> Option<u8> {
    let hotbar_x = (res.width / 2.0).floor() - HOTBAR_WIDTH / 2.0;
    if gy < res.height - HOTBAR_HEIGHT {
        return None;
    }
    if gx < hotbar_x || gx >= hotbar_x + HOTBAR_WIDTH {
        return None;
    }
    let slot = ((gx - hotbar_x) / SLOT_PITCH).floor();
    if slot > 8.0 {
        return None;
    }
    Some(slot as u8)
}

/// `hud.draw`: the whole HUD for one frame.
pub fn draw(
    gl: &mut dyn Gl,
    ui: Ui,
    inventory: &game::Inventory,
    player: &game::Player,
    submerged: bool,
    update_counter: i32,
) {
    let health = player.health;
    let hotbar_x = (ui.res.width / 2.0).floor() - HOTBAR_WIDTH / 2.0;
    let hotbar_y = ui.res.height - HOTBAR_HEIGHT;

    gui::begin_overlay(gl);

    let mut chrome = MeshBuilder::default();
    gui::append_rect(
        &mut chrome,
        hotbar_x,
        hotbar_y,
        HOTBAR_WIDTH,
        HOTBAR_HEIGHT,
        gui::pixel_uv(
            0.0,
            0.0,
            HOTBAR_WIDTH,
            HOTBAR_HEIGHT,
            gui::GUI_TEXTURE_SIZE,
            gui::GUI_TEXTURE_SIZE,
        ),
        ui.res,
    );
    let highlight_x = hotbar_x - 1.0 + f32::from(inventory.selected) * SLOT_PITCH;
    gui::append_rect(
        &mut chrome,
        highlight_x,
        hotbar_y - 1.0,
        HIGHLIGHT_WIDTH,
        HIGHLIGHT_HEIGHT,
        gui::pixel_uv(
            0.0,
            22.0,
            HIGHLIGHT_WIDTH,
            HIGHLIGHT_HEIGHT,
            gui::GUI_TEXTURE_SIZE,
            gui::GUI_TEXTURE_SIZE,
        ),
        ui.res,
    );
    gui::draw_textured_mesh(gl, &chrome, &ui.shader, &ui.textures.gui);

    draw_crosshair(
        gl,
        ui,
        (ui.res.width / 2.0).floor(),
        (ui.res.height / 2.0).floor(),
    );

    let mut hearts = MeshBuilder::default();
    let heart_row_y = ui.res.height - HEART_ROW_OFFSET;
    let armor = inventory.total_armor_value();
    let flash = blinking(player.hurt_resistance);
    let mut jitter = JavaRandom::new(i64::from(update_counter.wrapping_mul(JITTER_SEED)));
    for i in 0..HEART_COUNT {
        let heart_x = hotbar_x + i as f32 * HEART_PITCH;
        let filled: i32 = (i * 2 + 1) as i32;

        if armor > 0 {
            let armor_x = hotbar_x + HOTBAR_WIDTH - HEART_SIZE - i as f32 * HEART_PITCH;
            let armor_u: f32 = if filled < armor {
                ARMOR_FULL_U
            } else if filled == armor {
                ARMOR_HALF_U
            } else {
                ARMOR_EMPTY_U
            };
            append_icon(&mut hearts, ui, armor_u, ARMOR_ROW_V, armor_x, heart_row_y);
        }

        let mut heart_y = heart_row_y;
        if health <= LOW_HEALTH {
            heart_y += jitter.next_int_bound(2) as f32;
        }

        let container_u: f32 = if flash {
            HEART_BLINK_U
        } else {
            HEART_CONTAINER_U
        };
        append_icon(&mut hearts, ui, container_u, 0.0, heart_x, heart_y);

        if flash {
            if filled < player.prev_health {
                append_icon(&mut hearts, ui, HEART_FLASH_FULL_U, 0.0, heart_x, heart_y);
            } else if filled == player.prev_health {
                append_icon(&mut hearts, ui, HEART_FLASH_HALF_U, 0.0, heart_x, heart_y);
            }
        }

        if filled < health {
            append_icon(&mut hearts, ui, HEART_FULL_U, 0.0, heart_x, heart_y);
        } else if filled == health {
            append_icon(&mut hearts, ui, HEART_HALF_U, 0.0, heart_x, heart_y);
        }
    }

    if submerged {
        let bubbles = air_bubbles(player.air);
        let bubble_y = heart_row_y - HEART_SIZE;
        for i in
            0..usize::try_from(bubbles.full + bubbles.popping).expect("bubble count is negative")
        {
            let bubble_x = hotbar_x + i as f32 * BUBBLE_PITCH;
            let bubble_u: f32 =
                if i < usize::try_from(bubbles.full).expect("full bubble count is negative") {
                    BUBBLE_FULL_U
                } else {
                    BUBBLE_POPPING_U
                };
            append_icon(&mut hearts, ui, bubble_u, BUBBLE_ROW_V, bubble_x, bubble_y);
        }
    }
    gui::draw_textured_mesh(gl, &hearts, &ui.shader, &ui.textures.icons);

    let mut block_icons = MeshBuilder::default();
    let mut item_icons = MeshBuilder::default();
    let mut bars = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for i in 0..game::hotbar_size as usize {
        let Some(stack) = inventory.slots[i] else {
            continue;
        };
        let slot_x = hotbar_x + 3.0 + i as f32 * SLOT_PITCH;
        let slot_y = hotbar_y + 3.0;
        gui::append_stack_icon(
            &mut block_icons,
            &mut item_icons,
            &mut bars,
            &mut text,
            &ui.font,
            stack,
            slot_x,
            slot_y,
            ui.res,
        );
    }

    gui::draw_textured_mesh(gl, &block_icons, &ui.shader, &ui.textures.terrain);
    gui::draw_textured_mesh(gl, &item_icons, &ui.shader, &ui.textures.items);
    gui::draw_color_mesh(gl, &bars, &ui.shader);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    let fade = player.sleep_fade();
    if fade > 0.0 {
        let mut veil = MeshBuilder::default();
        let alpha: u8 = (SLEEP_VEIL_ALPHA * fade) as u8;
        gui::append_rect_color(
            &mut veil,
            0.0,
            0.0,
            ui.res.width,
            ui.res.height,
            gui::OPAQUE_TEXEL,
            [
                SLEEP_VEIL_COLOR[0],
                SLEEP_VEIL_COLOR[1],
                SLEEP_VEIL_COLOR[2],
                alpha,
            ],
            ui.res,
        );
        gui::draw_textured_mesh(gl, &veil, &ui.shader, &ui.textures.gui);
    }

    gui::end_overlay(gl);
}

fn draw_crosshair(gl: &mut dyn Gl, ui: Ui, centre_x: f32, centre_y: f32) {
    let mut crosshair = MeshBuilder::default();
    gui::append_rect(
        &mut crosshair,
        centre_x - 7.0,
        centre_y - 7.0,
        CROSSHAIR_SIZE,
        CROSSHAIR_SIZE,
        gui::pixel_uv(
            0.0,
            0.0,
            CROSSHAIR_SIZE,
            CROSSHAIR_SIZE,
            gui::GUI_TEXTURE_SIZE,
            gui::GUI_TEXTURE_SIZE,
        ),
        ui.res,
    );
    gl.blend_func(gl::ONE_MINUS_DST_COLOR, gl::ONE_MINUS_SRC_COLOR);
    gl.color_mask(gl::TRUE, gl::TRUE, gl::TRUE, gl::FALSE);
    gui::draw_textured_mesh(gl, &crosshair, &ui.shader, &ui.textures.icons);
    gl.color_mask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
    gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

/// `hud.drawCursor`: the crosshair under the mouse, for screens with a cursor.
pub fn draw_cursor(gl: &mut dyn Gl, ui: Ui) {
    gui::begin_overlay(gl);
    draw_crosshair(
        gl,
        ui,
        (ui.mouse_x / ui.res.factor).floor(),
        (ui.mouse_y / ui.res.factor).floor(),
    );
    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_bubble_is_gone_by_the_time_the_lungs_are_empty() {
        let last = air_bubbles(1);
        assert_eq!(0, last.full);
        assert_eq!(1, last.popping);

        let empty = air_bubbles(0);
        assert_eq!(0, empty.full);
        assert_eq!(0, empty.popping);

        let drowning = air_bubbles(-19);
        assert_eq!(0, drowning.full);
        assert_eq!(0, drowning.popping);
    }

    #[test]
    fn the_hearts_blink_on_and_off_in_three_tick_stripes_after_a_hit() {
        assert!(!blinking(20));
        assert!(!blinking(19));
        assert!(!blinking(18));
        assert!(blinking(17));
        assert!(blinking(15));
        assert!(!blinking(14));
        assert!(!blinking(12));
        assert!(blinking(11));
        assert!(blinking(10));
    }
}
