//! Port of `src/render/screen/death.zig`.
//!
//! The "Game over!" screen: a red gradient veil, the title and the respawn /
//! title-menu buttons.

#![allow(non_upper_case_globals)]

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::button::{self, Button};
use crate::shims::gl::Gl;
use crate::shims::gui::{self, Scaled, Ui};

const title_color: [u8; 4] = [255, 255, 255, 255];
const veil_top: [u8; 4] = [80, 0, 0, 96];
const veil_bottom: [u8; 4] = [128, 48, 48, 160];

/// `death.Action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Respawn,
    TitleMenu,
}

#[derive(Clone, Copy)]
struct Entry {
    button: Button<'static>,
    action: Action,
}

/// `death.entries`.
fn entries(res: Scaled) -> [Entry; 2] {
    let cx = (res.width / 2.0).floor();
    let quarter = (res.height / 4.0).floor();
    [
        Entry {
            button: Button {
                x: cx - 100.0,
                y: quarter + 72.0,
                w: 200.0,
                label: b"Respawn",
                enabled: true,
            },
            action: Action::Respawn,
        },
        Entry {
            button: Button {
                x: cx - 100.0,
                y: quarter + 96.0,
                w: 200.0,
                label: b"Title menu",
                enabled: true,
            },
            action: Action::TitleMenu,
        },
    ]
}

/// `death.actionAt`.
pub fn action_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Action> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    for entry in entries(res) {
        if button::contains(&entry.button, gx, gy) {
            return Some(entry.action);
        }
    }
    None
}

/// `death.draw`.
///
/// `gl` stands in for the global `gl` bindings the original calls.
pub fn draw(gl: &mut dyn Gl, ui: Ui) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    gui::append_gradient_rect(
        &mut backgrounds,
        0.0,
        0.0,
        ui.res.width,
        ui.res.height,
        gui::opaque_texel,
        veil_top,
        veil_bottom,
        ui.res,
    );

    for entry in entries(ui.res) {
        button::append(
            &mut backgrounds,
            &mut text,
            &ui.font,
            &entry.button,
            button::contains(&entry.button, gx, gy),
            ui.res,
        );
    }

    let title: &[u8] = b"Game over!";
    gui::append_centered_text(&mut text, &ui.font, title, 30.0, title_color, ui.res);

    gui::draw_textured_mesh(gl, &backgrounds, ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, ui.shader, &ui.font);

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
    fn action_at_hits_the_respawn_and_title_menu_boxes_in_order() {
        // cx = 160, quarter = 60: respawn y = 132, title menu y = 156.
        assert_eq!(Some(Action::Respawn), action_at(100.0, 140.0, res()));
        assert_eq!(Some(Action::TitleMenu), action_at(100.0, 160.0, res()));
        assert_eq!(None, action_at(59.9, 140.0, res()));
        assert_eq!(None, action_at(100.0, 152.0, res()));
        assert_eq!(None, action_at(100.0, 176.0, res()));
    }
}
