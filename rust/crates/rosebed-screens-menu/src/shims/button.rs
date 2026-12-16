//! PORT-STUB: minimal stand-in for `src/render/button.zig`.
//!
//! The geometry, hover state and label placement are ported exactly; the mesh
//! output goes through the [`gui`] shim.

use super::font::Font;
use super::gui;
use super::mesh_builder::MeshBuilder;

const GUI_TEXTURE_SIZE: f32 = 256.0;
const TEX_ROW: f32 = 46.0;

pub const HEIGHT: f32 = 20.0;

pub const TEXT_NORMAL: [u8; 4] = [224, 224, 224, 255];
pub const TEXT_HOVER: [u8; 4] = [255, 255, 160, 255];
pub const TEXT_DISABLED: [u8; 4] = [160, 160, 160, 255];

#[derive(Clone, Copy, Debug)]
pub struct Button<'a> {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub label: &'a [u8],
    pub enabled: bool,
}

pub trait HasBounds {
    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn w(&self) -> f32;
}

impl HasBounds for Button<'_> {
    fn x(&self) -> f32 {
        self.x
    }

    fn y(&self) -> f32 {
        self.y
    }

    fn w(&self) -> f32 {
        self.w
    }
}

pub trait Entry: HasBounds {
    fn enabled(&self) -> bool {
        true
    }
}

impl Entry for Button<'_> {
    fn enabled(&self) -> bool {
        self.enabled
    }
}

pub fn contains<B: HasBounds + ?Sized>(button: &B, gx: f32, gy: f32) -> bool {
    gx >= button.x() && gx < button.x() + button.w() && gy >= button.y() && gy < button.y() + HEIGHT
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

pub fn index_at<E: Entry>(entries: &[E], gx: f32, gy: f32) -> Option<usize> {
    entries
        .iter()
        .position(|entry| entry.enabled() && contains(entry, gx, gy))
}

pub fn append_background(
    bg: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    state: f32,
    res: gui::Scaled,
) {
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
    res: gui::Scaled,
) {
    let label_width: f32 = font.string_width(label) as f32;
    let text_x = x + (w / 2.0).floor() - (label_width / 2.0).floor();
    let text_y = y + (HEIGHT - super::font::GLYPH_SIZE) / 2.0;
    gui::append_text_color(text, font, label, text_x, text_y, color, res);
}

pub fn append(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    button: Button<'_>,
    hovered: bool,
    res: gui::Scaled,
) {
    append_background(bg, button.x, button.y, button.w, hover_state(button, hovered), res);
    let color = if !button.enabled {
        TEXT_DISABLED
    } else if hovered {
        TEXT_HOVER
    } else {
        TEXT_NORMAL
    };
    append_label(text, font, button.x, button.y, button.w, button.label, color, res);
}
