// PORT-STUB: mirrors `rosebed_gui::button` (port of `src/render/button.zig`).
// `rosebed-gui` cannot be depended on yet (see `gui.rs`); this copy keeps the
// real crate's API shape over the real `rosebed-font` and the local gui
// adapter, so swapping it for the real module is a one-line import change.

use rosebed_font::font::Font;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::gui::{self, Scaled};

const GUI_TEXTURE_SIZE: f32 = 256.0;
const TEX_ROW: f32 = 46.0;

pub const HEIGHT: f32 = 20.0;

pub const TEXT_NORMAL: [u8; 4] = [224, 224, 224, 255];
pub const TEXT_HOVER: [u8; 4] = [255, 255, 160, 255];
pub const TEXT_DISABLED: [u8; 4] = [160, 160, 160, 255];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button<'a> {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub label: &'a str,
    pub enabled: bool,
}

pub fn contains(button: &Button<'_>, gx: f32, gy: f32) -> bool {
    gx >= button.x && gx < button.x + button.w && gy >= button.y && gy < button.y + HEIGHT
}

fn hover_state(button: Button<'_>, hovered: bool) -> f32 {
    if !button.enabled {
        return 0.0;
    }
    if hovered {
        return 2.0;
    }
    1.0
}

/// The original's `anytype` entries: anything that either is a button or has a
/// `button` field.
pub trait HasButton {
    fn button(&self) -> Button<'_>;
}

impl HasButton for Button<'_> {
    fn button(&self) -> Button<'_> {
        *self
    }
}

pub fn index_at<E: HasButton>(entries: &[E], gx: f32, gy: f32) -> Option<usize> {
    for (index, entry) in entries.iter().enumerate() {
        let hit = entry.button();
        if !hit.enabled {
            continue;
        }
        if contains(&hit, gx, gy) {
            return Some(index);
        }
    }
    None
}

pub fn append_all<E: HasButton>(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    entries: &[E],
    gx: f32,
    gy: f32,
    res: Scaled,
) {
    for entry in entries {
        let hit = entry.button();
        append(
            bg,
            text,
            font,
            hit,
            hit.enabled && contains(&hit, gx, gy),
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

#[allow(clippy::too_many_arguments)]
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
    let label_width: f32 = font.string_width(label) as f32;
    let text_x = x + (w / 2.0).floor() - (label_width / 2.0).floor();
    let text_y = y + (HEIGHT - Font::GLYPH_SIZE) / 2.0;
    gui::append_text_color(text, font, label, text_x, text_y, color, res);
}

pub fn append(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    button: Button<'_>,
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
