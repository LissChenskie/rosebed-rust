//! PORT-STUB: minimal local stand-in for `src/render/button.zig`.
//!
//! Extracted: the button box, hit testing and the mesh appenders the four
//! ported screens call.

use crate::shims::font::{self, Font};
use crate::shims::gui::{self, Scaled};
use crate::shims::mesh_builder::MeshBuilder;

const GUI_TEXTURE_SIZE: f32 = 256.0;
const TEX_ROW: f32 = 46.0;

pub const HEIGHT: f32 = 20.0;

pub const TEXT_NORMAL: [u8; 4] = [224, 224, 224, 255];
pub const TEXT_HOVER: [u8; 4] = [255, 255, 160, 255];
pub const TEXT_DISABLED: [u8; 4] = [160, 160, 160, 255];

/// PORT-STUB: `label` is `[]const u8` in Zig. Every label the ported screens
/// build is a string literal, so the shim borrows it for `'static`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub label: &'static str,
    pub enabled: bool,
}

/// PORT-STUB: the anonymous `struct { button: Button, hit: Hit }` entries the
/// screens build, named so it can implement [`ButtonEntry`].
#[derive(Clone, Copy, Debug)]
pub struct Entry<H> {
    pub button: Button,
    pub hit: H,
}

/// What `indexAt`/`appendAll` accept: a bare button or an entry carrying one.
pub trait ButtonEntry {
    fn button(&self) -> Button;
}

impl ButtonEntry for Button {
    fn button(&self) -> Button {
        *self
    }
}

impl<H> ButtonEntry for Entry<H> {
    fn button(&self) -> Button {
        self.button
    }
}

pub fn contains(button: &Button, gx: f32, gy: f32) -> bool {
    gx >= button.x && gx < button.x + button.w && gy >= button.y && gy < button.y + HEIGHT
}

fn hover_state(button: &Button, hovered: bool) -> f32 {
    if !button.enabled {
        return 0.0;
    }
    if hovered {
        return 2.0;
    }
    1.0
}

pub fn index_at<E: ButtonEntry>(entries: &[E], gx: f32, gy: f32) -> Option<usize> {
    for (index, entry) in entries.iter().enumerate() {
        let button = entry.button();
        if !button.enabled {
            continue;
        }
        if contains(&button, gx, gy) {
            return Some(index);
        }
    }
    None
}

pub fn append_all<E: ButtonEntry>(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    entries: &[E],
    gx: f32,
    gy: f32,
    res: Scaled,
) {
    for entry in entries {
        let button = entry.button();
        append(
            bg,
            text,
            font,
            &button,
            button.enabled && contains(&button, gx, gy),
            res,
        );
    }
}

pub fn append_background(bg: &mut MeshBuilder, x: f32, y: f32, w: f32, state: f32, res: Scaled) {
    let row = TEX_ROW + state * HEIGHT;
    let half = w / 2.0;
    gui::append_rect(
        bg,
        x,
        y,
        half,
        HEIGHT,
        gui::pixel_uv(0.0, row, half, HEIGHT, GUI_TEXTURE_SIZE, GUI_TEXTURE_SIZE),
        res,
    );
    gui::append_rect(
        bg,
        x + half,
        y,
        half,
        HEIGHT,
        gui::pixel_uv(
            200.0 - half,
            row,
            half,
            HEIGHT,
            GUI_TEXTURE_SIZE,
            GUI_TEXTURE_SIZE,
        ),
        res,
    );
}

pub fn append_label(
    text: &mut MeshBuilder,
    font: &Font,
    x: f32,
    y: f32,
    w: f32,
    label: &[u8],
    color: [u8; 4],
    res: Scaled,
) {
    let label_width = font.string_width(label) as f32;
    let text_x = x + (w / 2.0).floor() - (label_width / 2.0).floor();
    let text_y = y + (HEIGHT - font::GLYPH_SIZE) / 2.0;
    gui::append_text_color(text, font, label, text_x, text_y, color, res);
}

pub fn append(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    button: &Button,
    hovered: bool,
    res: Scaled,
) {
    append_background(
        bg,
        button.x,
        button.y,
        button.w,
        hover_state(button, hovered),
        res,
    );
    let color = if !button.enabled {
        TEXT_DISABLED
    } else if hovered {
        TEXT_HOVER
    } else {
        TEXT_NORMAL
    };
    append_label(
        text,
        font,
        button.x,
        button.y,
        button.w,
        button.label.as_bytes(),
        color,
        res,
    );
}
