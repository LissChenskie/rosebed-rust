//! Port of `src/render/screen/multiplayer.zig`.
//!
//! The multiplayer address form, plus the parsing helpers that turn the typed
//! `host:port` text into an address and back into the stored form.

use rosebed_font::text_field::{self, TextField};
use rosebed_gl::Gl;
use rosebed_gui::button::{self, Button};
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::entry::Entry;

const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const INFO_COLOR: [u8; 4] = [160, 160, 160, 255];

pub const FIELD_WIDTH: f32 = 200.0;
pub const DEFAULT_PORT: u16 = 25565;

const TITLE: &[u8] = b"Play Multiplayer";
const INFO1: &[u8] = b"Minecraft Multiplayer is currently not finished, but there";
const INFO2: &[u8] = b"is some buggy early testing going on.";
const IPINFO: &[u8] = b"Enter the IP of a server to connect to it:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    AddressField,
    Connect,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub address: TextField,
}

impl Default for State {
    fn default() -> State {
        State {
            address: TextField {
                focused: true,
                charset: text_field::Charset::Address,
                ..TextField::default()
            },
        }
    }
}

impl State {
    pub fn tick(&mut self) {
        self.address.tick();
    }

    pub fn type_text(&mut self, value: &[u8]) {
        self.address.insert(value);
    }

    pub fn backspace(&mut self) {
        self.address.backspace();
    }

    pub fn can_connect(&self) -> bool {
        !self.address.text().is_empty()
    }
}

pub fn init(last_server: &[u8]) -> State {
    let mut state = State::default();
    let mut typed = [0u8; text_field::MAX_LENGTH];
    let length = last_server.len().min(typed.len());
    for (c, out) in last_server[..length].iter().zip(typed[..length].iter_mut()) {
        *out = if *c == b'_' { b':' } else { *c };
    }
    state.address.set_text(&typed[..length]);
    state
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address<'a> {
    pub host: &'a [u8],
    pub port: u16,
}

pub fn parse_address(text: &[u8]) -> Address<'_> {
    let trimmed = trim(text, b" ");

    if !trimmed.is_empty() && trimmed[0] == b'[' {
        if let Some(close) = trimmed.iter().position(|&c| c == b']') {
            if close > 0 {
                let host = &trimmed[1..close];
                let rest = trim(&trimmed[close + 1..], b" ");
                if !rest.is_empty() && rest[0] == b':' {
                    return Address {
                        host,
                        port: parse_port(&rest[1..]),
                    };
                }
                return Address {
                    host,
                    port: DEFAULT_PORT,
                };
            }
        }
    }

    let mut parts = trimmed.split(|&c| c == b':');
    let host = parts.next().unwrap_or(trimmed);
    let Some(port_text) = parts.next() else {
        return Address {
            host: trimmed,
            port: DEFAULT_PORT,
        };
    };
    if parts.next().is_some() {
        return Address {
            host: trimmed,
            port: DEFAULT_PORT,
        };
    }
    Address {
        host,
        port: parse_port(port_text),
    }
}

fn parse_port(text: &[u8]) -> u16 {
    std::str::from_utf8(trim(text, b" "))
        .ok()
        .and_then(|text| text.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT)
}

pub fn stored_name<'a>(text: &[u8], out: &'a mut [u8]) -> &'a [u8] {
    let trimmed = trim(text, b" ");
    let length = trimmed.len().min(out.len());
    for (c, stored) in trimmed[..length].iter().zip(out[..length].iter_mut()) {
        *stored = if *c == b':' { b'_' } else { *c };
    }
    &out[..length]
}

/// `std.mem.trim(u8, bytes, cutset)`.
fn trim<'a>(bytes: &'a [u8], cutset: &[u8]) -> &'a [u8] {
    let start = bytes
        .iter()
        .position(|b| !cutset.contains(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !cutset.contains(b))
        .map_or(start, |index| index + 1);
    &bytes[start..end]
}

pub fn address_rect(res: Scaled) -> text_field::Rect {
    text_field::Rect {
        x: (res.width / 2.0).floor() - FIELD_WIDTH / 2.0,
        y: (res.height / 4.0).floor() + 58.0,
        w: FIELD_WIDTH,
    }
}

/// `text_field` carries its own `Scaled` (it cannot import `rosebed-gui`,
/// which depends on it), so convert the gui resolution at the call.
fn text_field_res(res: Scaled) -> text_field::Scaled {
    text_field::Scaled {
        factor: res.factor,
        ortho_width: res.ortho_width,
        ortho_height: res.ortho_height,
        width: res.width,
        height: res.height,
    }
}

fn buttons(res: Scaled, can_connect: bool) -> [Entry<'static, Hit>; 2] {
    let cx = (res.width / 2.0).floor();
    let quarter = (res.height / 4.0).floor();
    [
        Entry {
            button: Button {
                x: cx - 100.0,
                y: quarter + 96.0 + 12.0,
                w: 200.0,
                label: "Connect",
                enabled: can_connect,
            },
            hit: Hit::Connect,
        },
        Entry {
            button: Button {
                x: cx - 100.0,
                y: quarter + 120.0 + 12.0,
                w: 200.0,
                label: "Cancel",
                enabled: true,
            },
            hit: Hit::Cancel,
        },
    ]
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled, state: &State) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;

    if text_field::contains(address_rect(res), gx, gy) {
        return Some(Hit::AddressField);
    }

    let list = buttons(res, state.can_connect());
    if let Some(index) = button::index_at(&list, gx, gy) {
        return Some(list[index].hit);
    }
    None
}

pub fn draw(gl: &mut dyn Gl, ui: gui::Ui, state: &State) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_dirt_background(gl, ui);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    button::append_all(
        &mut backgrounds,
        &mut text,
        &ui.font,
        &buttons(ui.res, state.can_connect()),
        gx,
        gy,
        ui.res,
    );

    let cx = (ui.res.width / 2.0).floor();
    let quarter = (ui.res.height / 4.0).floor();

    let title_width = ui.font.string_width(TITLE) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        TITLE,
        cx - title_width / 2.0,
        quarter - 40.0,
        TITLE_COLOR,
        ui.res,
    );
    gui::append_text_color(
        &mut text,
        &ui.font,
        INFO1,
        cx - 140.0,
        quarter,
        INFO_COLOR,
        ui.res,
    );
    gui::append_text_color(
        &mut text,
        &ui.font,
        INFO2,
        cx - 140.0,
        quarter + 9.0,
        INFO_COLOR,
        ui.res,
    );
    gui::append_text_color(
        &mut text,
        &ui.font,
        IPINFO,
        cx - 140.0,
        quarter + 36.0,
        INFO_COLOR,
        ui.res,
    );

    text_field::append(
        &mut backgrounds,
        &mut text,
        &ui.font,
        &state.address,
        address_rect(ui.res),
        text_field_res(ui.res),
    );

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);

    backgrounds.deinit();
    text.deinit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_always_live_connect_only_with_an_address() {
        let res = gui::scaled_resolution(640.0, 480.0, 1.0);
        let cx = (res.width / 2.0).floor();
        let quarter = (res.height / 4.0).floor();

        let empty = init(b"");
        assert_eq!(None, hit_at(cx, quarter + 96.0 + 12.0 + 10.0, res, &empty));
        assert_eq!(
            Some(Hit::Cancel),
            hit_at(cx, quarter + 120.0 + 12.0 + 10.0, res, &empty)
        );

        let filled = init(b"localhost");
        assert_eq!(
            Some(Hit::Connect),
            hit_at(cx, quarter + 96.0 + 12.0 + 10.0, res, &filled)
        );
    }
}
