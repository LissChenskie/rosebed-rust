//! Port of `src/render/screen/controls.zig`.

use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_sdl3::keycode::Keycode;
use rosebed_settings::settings::Settings;

use crate::shims::button::{self, Button, HasButton};
use crate::shims::gui::{self, Scaled};

pub use crate::shims::gui::Backdrop;
pub use rosebed_settings::settings::Binding;

const BIND_WIDTH: f32 = 70.0;
const DESCRIPTION_GAP: f32 = 6.0;
const DESCRIPTION_OFFSET_Y: f32 = 7.0;
const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const DESCRIPTION_COLOR: [u8; 4] = [255, 255, 255, 255];
const UNKNOWN_KEY: &str = "???";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Binding(Binding),
    Done,
}

/// `std.enums.values(Binding)`.
const ORDER: [Binding; 10] = Binding::ALL;

#[derive(Clone, Copy, Debug)]
struct Control {
    x: f32,
    y: f32,
    w: f32,
    hit: Hit,
}

impl HasButton for Control {
    fn button(&self) -> Button<'_> {
        Button {
            x: self.x,
            y: self.y,
            w: self.w,
            label: "",
            enabled: true,
        }
    }
}

fn controls(scaled_width: f32, scaled_height: f32) -> [Control; ORDER.len() + 1] {
    let cx = (scaled_width / 2.0).floor();
    let sixth = (scaled_height / 6.0).floor();
    // The Zig original leaves the array undefined and fills every slot below.
    let mut result = [Control {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        hit: Hit::Done,
    }; ORDER.len() + 1];
    for (i, binding) in ORDER.iter().enumerate() {
        let column = (i % 2) as f32;
        let row = (i >> 1) as f32;
        result[i] = Control {
            x: cx - 155.0 + column * 160.0,
            y: sixth + row * 24.0,
            w: BIND_WIDTH,
            hit: Hit::Binding(*binding),
        };
    }
    result[ORDER.len()] = Control {
        x: cx - 100.0,
        y: sixth + 168.0,
        w: 200.0,
        hit: Hit::Done,
    };
    result
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let list = controls(res.width, res.height);
    if let Some(index) = button::index_at(&list, gx, gy) {
        return Some(list[index].hit);
    }
    None
}

pub fn key_name(code: u32) -> &'static str {
    let Some(key) = Keycode::from_sdl(code) else {
        return UNKNOWN_KEY;
    };
    named_key(key).unwrap_or(UNKNOWN_KEY)
}

/// PORT-STUB: `rosebed_sdl3::keyboard::get_key_name` is gated behind
/// rosebed-sdl3's `runtime` feature (it calls into native SDL3) and returns an
/// owned `String`, while this screen builds with the default `no-link`
/// feature and wants a `&'static str`. The table below keeps exactly the names
/// the extracted Zig behaviour gave: space, letters and left shift.
fn named_key(key: Keycode) -> Option<&'static str> {
    const LETTER_NAMES: [&str; 26] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
        "S", "T", "U", "V", "W", "X", "Y", "Z",
    ];

    let code = key.to_sdl();
    if code == u32::from(b' ') {
        return Some("Space");
    }
    if (u32::from(b'a')..=u32::from(b'z')).contains(&code) {
        // SDL names letters by their shifted (uppercase) form.
        return Some(LETTER_NAMES[(code - u32::from(b'a')) as usize]);
    }
    // SDL keycodes for modifiers carry the scancode mask.
    const SCANCODE_MASK: u32 = 1 << 30;
    if code == SCANCODE_MASK | 225 {
        return Some("Left Shift");
    }
    None
}

/// `std.mem.print(buf, "> {s} <", .{name}) catch name`.
fn print_into<'a>(buf: &'a mut [u8], name: &str) -> Option<&'a str> {
    let needed = name.len() + 4;
    if needed > buf.len() {
        return None;
    }
    buf[..2].copy_from_slice(b"> ");
    buf[2..2 + name.len()].copy_from_slice(name.as_bytes());
    buf[2 + name.len()..needed].copy_from_slice(b" <");
    std::str::from_utf8(&buf[..needed]).ok()
}

fn control_label<'a>(
    hit: Hit,
    settings: &Settings,
    rebinding: Option<Binding>,
    buf: &'a mut [u8],
) -> &'a str {
    let binding = match hit {
        Hit::Done => return "Done",
        Hit::Binding(b) => b,
    };
    let name = key_name(settings.keys.get(binding));
    if rebinding != Some(binding) {
        return name;
    }
    print_into(buf, name).unwrap_or(name)
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    settings: &Settings,
    backdrop: Backdrop,
    rebinding: Option<Binding>,
) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_backdrop(gl, *ui, backdrop);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for control in controls(ui.res.width, ui.res.height) {
        let hitbox = control.button();
        let hovered = button::contains(&hitbox, gx, gy);
        let mut buf = [0u8; 64];
        let label = control_label(control.hit, settings, rebinding, &mut buf);
        let entry = Button {
            x: control.x,
            y: control.y,
            w: control.w,
            label,
            enabled: true,
        };
        button::append(&mut backgrounds, &mut text, &ui.font, entry, hovered, ui.res);
        match control.hit {
            Hit::Binding(binding) => gui::append_text_color(
                &mut text,
                &ui.font,
                binding.label().as_bytes(),
                control.x + control.w + DESCRIPTION_GAP,
                control.y + DESCRIPTION_OFFSET_Y,
                DESCRIPTION_COLOR,
                ui.res,
            ),
            Hit::Done => {}
        }
    }

    let title = "Controls";
    gui::append_centered_text(&mut text, &ui.font, title.as_bytes(), 20.0, TITLE_COLOR, ui.res);

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ten_bindings_sit_in_two_columns_of_five_rows() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let list = controls(res.width, res.height);
        assert_eq!(11, list.len());
        assert_eq!(5.0, list[0].x);
        assert_eq!(165.0, list[1].x);
        assert_eq!(list[0].y, list[1].y);
        assert_eq!(list[0].y + 24.0, list[2].y);
        assert_eq!(list[0].y + 96.0, list[8].y);
        assert_eq!(70.0, list[0].w);
    }
}
