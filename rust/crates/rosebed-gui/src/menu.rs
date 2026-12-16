//! Port of `src/render/menu.zig`.

use rosebed_core::math::util;
use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::button::{self, HasButton};
use crate::gui::{self, Scaled, Ui};

const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const SAVING_LABEL: &str = "Saving level..";
const SAVING_HOLD_TICKS: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    ResumeGame,
    Achievements,
    Statistics,
    Options,
    QuitToTitle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    button: button::Button<'static>,
    action: Option<Action>,
}

impl HasButton for Entry {
    fn button(&self) -> button::Button<'_> {
        self.button
    }
}

fn entries(scaled_width: f32, scaled_height: f32) -> [Entry; 5] {
    let cx = (scaled_width / 2.0).floor();
    let quarter = (scaled_height / 4.0).floor();
    let top = quarter - 16.0;
    [
        Entry {
            button: button::Button {
                x: cx - 100.0,
                y: top + 24.0,
                w: 200.0,
                label: "Back to game",
                enabled: true,
            },
            action: Some(Action::ResumeGame),
        },
        Entry {
            button: button::Button {
                x: cx - 100.0,
                y: top + 48.0,
                w: 98.0,
                label: "Achievements",
                enabled: true,
            },
            action: Some(Action::Achievements),
        },
        Entry {
            button: button::Button {
                x: cx + 2.0,
                y: top + 48.0,
                w: 98.0,
                label: "Statistics",
                enabled: true,
            },
            action: Some(Action::Statistics),
        },
        Entry {
            button: button::Button {
                x: cx - 100.0,
                y: top + 96.0,
                w: 200.0,
                label: "Options...",
                enabled: true,
            },
            action: Some(Action::Options),
        },
        Entry {
            button: button::Button {
                x: cx - 100.0,
                y: top + 120.0,
                w: 200.0,
                label: "Save and quit to title",
                enabled: true,
            },
            action: Some(Action::QuitToTitle),
        },
    ]
}

pub fn action_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Action> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let list = entries(res.width, res.height);
    if let Some(index) = button::index_at(&list, gx, gy) {
        return list[index].action;
    }
    None
}

pub fn saving_color(ticks: u32, partial: f32) -> [u8; 4] {
    let phase = ((ticks % 10) as f32 + partial) / 10.0;
    let pulse = util::sin(phase * std::f32::consts::PI * 2.0) * 0.2 + 0.8;
    let level: u8 = (255.0 * pulse) as u8;
    [level, level, level, 255]
}

/// `gl` is threaded through because the GUI only records the draw calls; the
/// application owns the live GL context.
pub fn draw(gl: &mut dyn Gl, ui: Ui, saving: bool, ticks: u32, partial: f32) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    gui::append_veil(&mut backgrounds, ui.res);

    for entry in entries(ui.res.width, ui.res.height) {
        let hovered = button::contains(&entry.button, gx, gy);
        button::append(
            &mut backgrounds,
            &mut text,
            &ui.font,
            entry.button,
            hovered,
            ui.res,
        );
    }

    if saving || ticks < SAVING_HOLD_TICKS {
        gui::append_text_color(
            &mut text,
            &ui.font,
            SAVING_LABEL.as_bytes(),
            8.0,
            ui.res.height - 16.0,
            saving_color(ticks, partial),
            ui.res,
        );
    }

    let title = "Game menu";
    gui::append_centered_text(
        &mut text,
        &ui.font,
        title.as_bytes(),
        40.0,
        TITLE_COLOR,
        ui.res,
    );

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[test]
fn the_saving_pulse_swings_between_the_originals_dim_and_bright_grey() {
    assert_eq!([204, 204, 204, 255], saving_color(0, 0.0));

    let mut dimmest: u8 = 255;
    let mut brightest: u8 = 0;
    for tick in 0..10u32 {
        for step in 0..10u32 {
            let color = saving_color(tick, step as f32 / 10.0);
            assert_eq!(color[0], color[1]);
            assert_eq!(color[0], color[2]);
            assert_eq!(255, color[3]);
            dimmest = dimmest.min(color[0]);
            brightest = brightest.max(color[0]);
        }
    }
    assert_eq!(153, dimmest);
    assert_eq!(255, brightest);
}
