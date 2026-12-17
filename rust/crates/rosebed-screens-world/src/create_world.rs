//! Port of `src/render/screen/create_world.zig`.
//!
//! The create/rename world form: two text fields, a confirm and a cancel
//! button, and the seed-to-number helper the game uses once the form is
//! submitted.

use rosebed_font::text_field::{self, TextField};
use rosebed_gl::Gl;
use rosebed_gui::button::{self, Button};
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::entry::Entry;

const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const LABEL_COLOR: [u8; 4] = [160, 160, 160, 255];

pub const FIELD_WIDTH: f32 = 200.0;
pub const NAME_Y: f32 = 60.0;
pub const SEED_Y: f32 = 116.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Create,
    Rename,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    NameField,
    SeedField,
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub mode: Mode,
    pub name: TextField,
    pub seed: TextField,
    /// PORT-STUB: Zig leaves this array `undefined` and tracks the valid prefix
    /// in `folder_len`. Rust cannot hold uninitialised bytes safely, so the
    /// tail is zeroed instead; only `[..folder_len]` is ever read, and
    /// `set_folder_name` writes that prefix before it can be read.
    pub folder: [u8; 64],
    pub folder_len: usize,
}

impl State {
    pub fn folder_name(&self) -> &[u8] {
        &self.folder[..self.folder_len]
    }

    pub fn set_folder_name(&mut self, value: &[u8]) {
        self.folder_len = value.len().min(self.folder.len());
        self.folder[..self.folder_len].copy_from_slice(&value[..self.folder_len]);
    }

    pub fn tick(&mut self) {
        self.name.tick();
        self.seed.tick();
    }

    pub fn focus(&mut self, hit: Hit) {
        self.name.focused = hit == Hit::NameField;
        self.seed.focused = hit == Hit::SeedField && self.mode == Mode::Create;
    }

    pub fn type_text(&mut self, value: &[u8]) {
        if self.name.focused {
            self.name.insert(value);
        }
        if self.seed.focused {
            self.seed.insert(value);
        }
    }

    pub fn backspace(&mut self) {
        if self.name.focused {
            self.name.backspace();
        }
        if self.seed.focused {
            self.seed.backspace();
        }
    }
}

pub fn init(mode: Mode) -> State {
    State {
        mode,
        name: TextField {
            focused: true,
            ..TextField::default()
        },
        seed: TextField::default(),
        folder: [0; 64],
        folder_len: 0,
    }
}

pub fn field_left(res: Scaled) -> f32 {
    (res.width / 2.0).floor() - FIELD_WIDTH / 2.0
}

pub fn name_rect(res: Scaled) -> text_field::Rect {
    text_field::Rect {
        x: field_left(res),
        y: NAME_Y,
        w: FIELD_WIDTH,
    }
}

pub fn seed_rect(res: Scaled) -> text_field::Rect {
    text_field::Rect {
        x: field_left(res),
        y: SEED_Y,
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

fn confirm_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Create => "Create New World",
        Mode::Rename => "Rename",
    }
}

fn buttons(res: Scaled, mode: Mode, can_confirm: bool) -> [Entry<'static, Hit>; 2] {
    let cx = (res.width / 2.0).floor();
    let quarter = (res.height / 4.0).floor();
    [
        Entry {
            button: Button {
                x: cx - 100.0,
                y: quarter + 96.0 + 12.0,
                w: 200.0,
                label: confirm_label(mode),
                enabled: can_confirm,
            },
            hit: Hit::Confirm,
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

    if text_field::contains(name_rect(res), gx, gy) {
        return Some(Hit::NameField);
    }
    if state.mode == Mode::Create && text_field::contains(seed_rect(res), gx, gy) {
        return Some(Hit::SeedField);
    }

    let list = buttons(res, state.mode, !state.name.text().is_empty());
    if let Some(index) = button::index_at(&list, gx, gy) {
        return Some(list[index].hit);
    }
    None
}

/// `std.mem.print` into the 96-byte line buffer: the formatted text when it
/// fits, the bare prefix when it does not.
fn folder_line<'a>(buffer: &'a mut [u8; 96], folder: &[u8]) -> &'a [u8] {
    const PREFIX: &[u8] = b"Will be saved in: ";
    const FALLBACK: &[u8] = b"Will be saved in:";
    let end = PREFIX.len() + folder.len();
    if end > buffer.len() {
        return FALLBACK;
    }
    buffer[..PREFIX.len()].copy_from_slice(PREFIX);
    buffer[PREFIX.len()..end].copy_from_slice(folder);
    &buffer[..end]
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
        &buttons(ui.res, state.mode, !state.name.text().is_empty()),
        gx,
        gy,
        ui.res,
    );

    text_field::append(
        &mut backgrounds,
        &mut text,
        &ui.font,
        &state.name,
        name_rect(ui.res),
        text_field_res(ui.res),
    );
    if state.mode == Mode::Create {
        text_field::append(
            &mut backgrounds,
            &mut text,
            &ui.font,
            &state.seed,
            seed_rect(ui.res),
            text_field_res(ui.res),
        );
    }

    let left = field_left(ui.res);
    let title = match state.mode {
        Mode::Create => "Create New World",
        Mode::Rename => "Rename World",
    };
    gui::append_centered_text(
        &mut text,
        &ui.font,
        title.as_bytes(),
        (ui.res.height / 4.0).floor() - 60.0 + 20.0,
        TITLE_COLOR,
        ui.res,
    );

    gui::append_text_color(
        &mut text,
        &ui.font,
        b"World Name",
        left,
        47.0,
        LABEL_COLOR,
        ui.res,
    );

    if state.mode == Mode::Create {
        let mut folder_buffer = [0u8; 96];
        let line = folder_line(&mut folder_buffer, state.folder_name());
        gui::append_text_color(&mut text, &ui.font, line, left, 85.0, LABEL_COLOR, ui.res);
        gui::append_text_color(
            &mut text,
            &ui.font,
            b"Seed for the World Generator",
            left,
            104.0,
            LABEL_COLOR,
            ui.res,
        );
        gui::append_text_color(
            &mut text,
            &ui.font,
            b"Leave blank for a random seed",
            left,
            140.0,
            LABEL_COLOR,
            ui.res,
        );
    }

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);

    backgrounds.deinit();
    text.deinit();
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

pub fn seed_from_text(text: &[u8], fallback: i64) -> i64 {
    let trimmed = trim(text, b" \t");
    if trimmed.is_empty() {
        return fallback;
    }
    if let Some(parsed) = std::str::from_utf8(trimmed)
        .ok()
        .and_then(|text| text.parse::<i64>().ok())
    {
        if parsed != 0 {
            return parsed;
        }
        return fallback;
    }

    let mut hash: i32 = 0;
    for &c in trimmed {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(c));
    }
    i64::from(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_line_fills_the_96_byte_buffer_and_falls_back_on_overflow() {
        let mut buffer = [0u8; 96];
        assert_eq!(
            b"Will be saved in: My World",
            folder_line(&mut buffer, b"My World")
        );

        let exact = vec![b'x'; 96 - b"Will be saved in: ".len()];
        assert_eq!(96, folder_line(&mut buffer, &exact).len());

        let overflow = vec![b'x'; 96 - b"Will be saved in: ".len() + 1];
        assert_eq!(b"Will be saved in:", folder_line(&mut buffer, &overflow));
    }

    #[test]
    fn clicking_the_fields_focuses_exactly_one_of_them() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let mut state = init(Mode::Create);

        let left = field_left(res);
        assert_eq!(
            Some(Hit::NameField),
            hit_at(
                (left + 10.0) * res.factor,
                (NAME_Y + 10.0) * res.factor,
                res,
                &state
            )
        );
        assert_eq!(
            Some(Hit::SeedField),
            hit_at(
                (left + 10.0) * res.factor,
                (SEED_Y + 10.0) * res.factor,
                res,
                &state
            )
        );

        state.focus(Hit::SeedField);
        assert!(!state.name.focused);
        assert!(state.seed.focused);
    }

    #[test]
    fn typing_goes_to_whichever_field_has_focus() {
        let mut state = init(Mode::Create);

        state.type_text(b"Hello");
        assert_eq!(b"Hello", state.name.text());
        assert_eq!(b"", state.seed.text());

        state.focus(Hit::SeedField);
        state.type_text(b"123");
        assert_eq!(b"Hello", state.name.text());
        assert_eq!(b"123", state.seed.text());

        state.backspace();
        assert_eq!(b"12", state.seed.text());
    }

    #[test]
    fn the_fields_and_buttons_follow_the_window_when_it_is_resized() {
        let mut state = init(Mode::Create);
        state.name.insert(b"New World");

        let small = gui::scaled_resolution(854.0, 480.0, 1000.0);
        let wide = gui::scaled_resolution(1600.0, 900.0, 1000.0);
        assert!(field_left(small) != field_left(wide));

        for res in [small, wide] {
            let name = name_rect(res);
            assert_eq!(
                Some(Hit::NameField),
                hit_at(
                    (name.x + name.w / 2.0) * res.factor,
                    (name.y + 10.0) * res.factor,
                    res,
                    &state
                )
            );

            let seed = seed_rect(res);
            assert_eq!(
                Some(Hit::SeedField),
                hit_at(
                    (seed.x + seed.w / 2.0) * res.factor,
                    (seed.y + 10.0) * res.factor,
                    res,
                    &state
                )
            );

            let confirm = buttons(res, Mode::Create, true)[0].button;
            assert_eq!(
                Some(Hit::Confirm),
                hit_at(
                    (confirm.x + confirm.w / 2.0) * res.factor,
                    (confirm.y + 10.0) * res.factor,
                    res,
                    &state
                )
            );

            assert_eq!(name.x, seed.x);
            assert_eq!((res.width / 2.0).floor(), name.x + name.w / 2.0);
        }
    }
}
