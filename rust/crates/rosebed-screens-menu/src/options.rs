//! Port of `src/render/screen/options.zig`: the options menu.

use rosebed_font::font::Font;
use rosebed_gl::Gl;
use rosebed_gui::button;
use rosebed_gui::button::HasButton;
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_settings::settings::Settings;

pub use rosebed_gui::gui::Backdrop;

const TOUCH: bool = cfg!(any(target_os = "android", target_os = "ios"));

const GUI_TEXTURE_SIZE: f32 = 256.0;
const OPT_WIDTH: f32 = 150.0;
const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Music,
    Sound,
    Sensitivity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Slider(Slider),
    ToggleInvert,
    ToggleAutoJump,
    CycleTouchScheme,
    CycleTouchButtons,
    CycleDifficulty,
    Video,
    Controls,
    Done,
}

#[derive(Clone, Copy, Debug)]
struct Control {
    x: f32,
    y: f32,
    w: f32,
    hit: Hit,
}

impl button::HasButton for Control {
    fn button(&self) -> button::Button<'_> {
        button::Button {
            x: self.x,
            y: self.y,
            w: self.w,
            label: "",
            enabled: true,
        }
    }
}

fn controls(scaled_width: f32, scaled_height: f32) -> Vec<Control> {
    let cx = (scaled_width / 2.0).floor();
    let sixth = (scaled_height / 6.0).floor();
    let left = cx - 155.0;
    let right = cx - 155.0 + 160.0;
    let mut list = vec![
        Control {
            x: left,
            y: sixth,
            w: OPT_WIDTH,
            hit: Hit::Slider(Slider::Music),
        },
        Control {
            x: right,
            y: sixth,
            w: OPT_WIDTH,
            hit: Hit::Slider(Slider::Sound),
        },
        Control {
            x: left,
            y: sixth + 24.0,
            w: OPT_WIDTH,
            hit: Hit::ToggleInvert,
        },
        Control {
            x: right,
            y: sixth + 24.0,
            w: OPT_WIDTH,
            hit: Hit::Slider(Slider::Sensitivity),
        },
        Control {
            x: left,
            y: sixth + 48.0,
            w: OPT_WIDTH,
            hit: Hit::CycleDifficulty,
        },
    ];
    if TOUCH {
        list.push(Control {
            x: right,
            y: sixth + 48.0,
            w: OPT_WIDTH,
            hit: Hit::ToggleAutoJump,
        });
        list.push(Control {
            x: left,
            y: sixth + 72.0,
            w: OPT_WIDTH,
            hit: Hit::CycleTouchScheme,
        });
        list.push(Control {
            x: right,
            y: sixth + 72.0,
            w: OPT_WIDTH,
            hit: Hit::CycleTouchButtons,
        });
    }
    list.push(Control {
        x: cx - 100.0,
        y: sixth + 96.0 + 12.0,
        w: 200.0,
        hit: Hit::Video,
    });
    list.push(Control {
        x: cx - 100.0,
        y: sixth + 120.0 + 12.0,
        w: 200.0,
        hit: Hit::Controls,
    });
    list.push(Control {
        x: cx - 100.0,
        y: sixth + 168.0,
        w: 200.0,
        hit: Hit::Done,
    });
    list
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let list = controls(res.width, res.height);
    let index = button::index_at(&list, gx, gy)?;
    Some(list[index].hit)
}

fn slider_x(which: Slider, scaled_width: f32) -> f32 {
    let cx = (scaled_width / 2.0).floor();
    match which {
        Slider::Music => cx - 155.0,
        Slider::Sensitivity | Slider::Sound => cx - 155.0 + 160.0,
    }
}

pub fn slider_value_at(which: Slider, mouse_x: f32, res: Scaled) -> f32 {
    let gx = mouse_x / res.factor;
    let x = slider_x(which, res.width);
    let value = (gx - (x + 4.0)) / (OPT_WIDTH - 8.0);
    value.clamp(0.0, 1.0)
}

fn percent_label(prefix: &str, value: f32, scale: f32) -> String {
    if value == 0.0 {
        return format!("{prefix}OFF");
    }
    format!("{prefix}{}%", (value * scale) as u32)
}

fn control_label(hit: Hit, settings: Settings) -> String {
    match hit {
        Hit::Slider(which) => match which {
            Slider::Music => percent_label("Music: ", settings.music_volume, 100.0),
            Slider::Sound => percent_label("Sound: ", settings.sound_volume, 100.0),
            Slider::Sensitivity => {
                if settings.sensitivity == 0.0 {
                    "Sensitivity: *yawn*".to_string()
                } else if settings.sensitivity == 1.0 {
                    "Sensitivity: HYPERSPEED!!!".to_string()
                } else {
                    format!(
                        "Sensitivity: {}%",
                        (settings.sensitivity * 200.0) as u32
                    )
                }
            }
        },
        Hit::ToggleInvert => {
            if settings.invert_mouse {
                "Invert Mouse: ON"
            } else {
                "Invert Mouse: OFF"
            }
            .to_string()
        }
        Hit::ToggleAutoJump => {
            if settings.auto_jump {
                "Auto-Jump: ON"
            } else {
                "Auto-Jump: OFF"
            }
            .to_string()
        }
        Hit::CycleTouchScheme => format!("Controls: {}", settings.touch_scheme.label()),
        Hit::CycleTouchButtons => format!("Buttons: {}", settings.touch_buttons.label()),
        Hit::CycleDifficulty => format!("Difficulty: {}", settings.difficulty.label()),
        Hit::Video => "Video Settings...".to_string(),
        Hit::Controls => "Controls...".to_string(),
        Hit::Done => "Done".to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn append_slider(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    control: Control,
    value: f32,
    label: &str,
    hovered: bool,
    res: Scaled,
) {
    button::append_background(bg, control.x, control.y, control.w, 0.0, res);
    let handle_x = control.x + value * (control.w - 8.0);
    gui::append_rect(
        bg,
        handle_x,
        control.y,
        4.0,
        button::HEIGHT,
        gui::pixel_uv(
            0.0,
            66.0,
            4.0,
            button::HEIGHT,
            GUI_TEXTURE_SIZE,
            GUI_TEXTURE_SIZE,
        ),
        res,
    );
    gui::append_rect(
        bg,
        handle_x + 4.0,
        control.y,
        4.0,
        button::HEIGHT,
        gui::pixel_uv(
            196.0,
            66.0,
            4.0,
            button::HEIGHT,
            GUI_TEXTURE_SIZE,
            GUI_TEXTURE_SIZE,
        ),
        res,
    );
    let color = if hovered {
        button::TEXT_HOVER
    } else {
        button::TEXT_NORMAL
    };
    button::append_label(text, font, control.x, control.y, control.w, label.as_bytes(), color, res);
}

pub fn draw(gl: &mut dyn Gl, ui: gui::Ui, settings: Settings, backdrop: Backdrop) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_backdrop(gl, ui, backdrop);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for control in controls(ui.res.width, ui.res.height) {
        let hovered = button::contains(&control.button(), gx, gy);
        let label = control_label(control.hit, settings);
        match control.hit {
            Hit::Slider(which) => {
                let value = match which {
                    Slider::Music => settings.music_volume,
                    Slider::Sound => settings.sound_volume,
                    Slider::Sensitivity => settings.sensitivity,
                };
                append_slider(
                    &mut backgrounds,
                    &mut text,
                    &ui.font,
                    control,
                    value,
                    &label,
                    hovered,
                    ui.res,
                );
            }
            _ => button::append(
                &mut backgrounds,
                &mut text,
                &ui.font,
                button::Button {
                    x: control.x,
                    y: control.y,
                    w: control.w,
                    label: &label,
                    enabled: true,
                },
                hovered,
                ui.res,
            ),
        }
    }

    let title = "Options";
    gui::append_centered_text(&mut text, &ui.font, title.as_bytes(), 20.0, TITLE_COLOR, ui.res);

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}
