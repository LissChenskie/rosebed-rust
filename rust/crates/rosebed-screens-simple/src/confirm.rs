//! Port of `src/render/screen/confirm.zig`.
//!
//! The generic yes/no prompt: a dirt background, a title and message line and
//! a confirm/cancel button pair. Hit testing and drawing share the same button
//! layout, exactly like the original.

#![allow(non_upper_case_globals)]

use rosebed_gl::Gl;
use rosebed_gui::button::{self, Button};
use rosebed_gui::gui::{self, Scaled, Ui};
use rosebed_render_core::mesh_builder::MeshBuilder;

const title_color: [u8; 4] = [255, 255, 255, 255];
const message_color: [u8; 4] = [255, 255, 255, 255];

/// `confirm.Hit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Confirm,
    Cancel,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    button: Button<'a>,
    hit: Hit,
}

/// `confirm.buttons`.
fn buttons<'a>(res: Scaled, confirm_label: &'a str) -> [Entry<'a>; 2] {
    let cx = (res.width / 2.0).floor();
    let top = (res.height / 6.0).floor() + 96.0;
    [
        Entry {
            button: Button {
                x: cx - 155.0,
                y: top,
                w: 150.0,
                label: confirm_label,
                enabled: true,
            },
            hit: Hit::Confirm,
        },
        Entry {
            button: Button {
                x: cx - 155.0 + 160.0,
                y: top,
                w: 150.0,
                label: "Cancel",
                enabled: true,
            },
            hit: Hit::Cancel,
        },
    ]
}

/// `confirm.hitAt`.
pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled, confirm_label: &[u8]) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let label = std::str::from_utf8(confirm_label).unwrap_or("");
    for entry in buttons(res, label) {
        if button::contains(&entry.button, gx, gy) {
            return Some(entry.hit);
        }
    }
    None
}

/// `confirm.draw`.
pub fn draw(gl: &mut dyn Gl, ui: Ui, title: &[u8], message: &[u8], confirm_label: &[u8]) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_dirt_background(gl, ui);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    let label = std::str::from_utf8(confirm_label).unwrap_or("");
    for entry in buttons(ui.res, label) {
        button::append(
            &mut backgrounds,
            &mut text,
            &ui.font,
            entry.button,
            button::contains(&entry.button, gx, gy),
            ui.res,
        );
    }

    gui::append_centered_text(&mut text, &ui.font, title, 70.0, title_color, ui.res);
    gui::append_centered_text(&mut text, &ui.font, message, 90.0, message_color, ui.res);

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res() -> Scaled {
        Scaled {
            factor: 1.0,
            ortho_width: 320.0,
            ortho_height: 240.0,
            width: 320.0,
            height: 240.0,
        }
    }

    #[test]
    fn hit_at_covers_the_confirm_and_cancel_boxes_and_nothing_between() {
        // cx = 160, top = 40 + 96 = 136; confirm x = 5, cancel x = 165.
        assert_eq!(Some(Hit::Confirm), hit_at(6.0, 140.0, res(), b"OK"));
        assert_eq!(Some(Hit::Confirm), hit_at(154.9, 155.9, res(), b"OK"));
        assert_eq!(None, hit_at(160.0, 140.0, res(), b"OK"));
        assert_eq!(Some(Hit::Cancel), hit_at(166.0, 150.0, res(), b"OK"));
        // The button height is 20: the bottom edge is exclusive.
        assert_eq!(None, hit_at(6.0, 156.0, res(), b"OK"));
        assert_eq!(None, hit_at(4.9, 140.0, res(), b"OK"));
    }

    #[test]
    fn hit_at_scales_the_mouse_by_the_gui_factor() {
        let scaled = Scaled {
            factor: 2.0,
            ..res()
        };
        assert_eq!(Some(Hit::Confirm), hit_at(12.0, 280.0, scaled, b"OK"));
    }
}
