// PORT-STUB: `button` is not ported yet; this mirrors `src/render/button.zig`.
// The GL draw calls collapse into the no-op mesh helpers of the gui shim.

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::font::Font;
use crate::shims::gui::{self, Scaled};

pub const GUI_TEXTURE_SIZE: f32 = 256.0;
pub const TEX_ROW: f32 = 46.0;

pub const HEIGHT: f32 = 20.0;

pub const TEXT_NORMAL: [u8; 4] = [224, 224, 224, 255];
pub const TEXT_HOVER: [u8; 4] = [255, 255, 160, 255];
pub const TEXT_DISABLED: [u8; 4] = [160, 160, 160, 255];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub label: String,
    pub enabled: bool,
}

impl Button {
    pub fn new(x: f32, y: f32, w: f32, label: impl Into<String>, enabled: bool) -> Button {
        Button {
            x,
            y,
            w,
            label: label.into(),
            enabled,
        }
    }
}

/// The x/y/w/enabled box `contains` and `indexAt` look at. The Zig versions
/// duck-type either a `Button` or any struct with x/y/w (and optionally
/// `enabled`), or an entry wrapping one in a `button` field; this trait is the
/// Rust spelling of that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitboxBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub enabled: bool,
}

pub trait Hitbox {
    fn hitbox(&self) -> HitboxBox;
    fn label(&self) -> &str {
        ""
    }
}

impl Hitbox for Button {
    fn hitbox(&self) -> HitboxBox {
        HitboxBox {
            x: self.x,
            y: self.y,
            w: self.w,
            enabled: self.enabled,
        }
    }

    fn label(&self) -> &str {
        &self.label
    }
}

pub fn contains<H: Hitbox + ?Sized>(button: &H, gx: f32, gy: f32) -> bool {
    let b = button.hitbox();
    gx >= b.x && gx < b.x + b.w && gy >= b.y && gy < b.y + HEIGHT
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

pub fn index_at<H: Hitbox>(entries: &[H], gx: f32, gy: f32) -> Option<usize> {
    for (index, entry) in entries.iter().enumerate() {
        if !entry.hitbox().enabled {
            continue;
        }
        if contains(entry, gx, gy) {
            return Some(index);
        }
    }
    None
}

pub fn append_all<H: Hitbox>(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    entries: &[H],
    gx: f32,
    gy: f32,
    res: Scaled,
) {
    for entry in entries {
        let b = entry.hitbox();
        let button = Button {
            x: b.x,
            y: b.y,
            w: b.w,
            label: entry.label().to_string(),
            enabled: b.enabled,
        };
        let hovered = button.enabled && contains(entry, gx, gy);
        append(bg, text, font, &button, hovered, res);
    }
}

pub fn append_background(
    bg: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    state: f32,
    res: Scaled,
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
        gui::pixel_uv(200.0 - half, row, half, HEIGHT, GUI_TEXTURE_SIZE, GUI_TEXTURE_SIZE),
        res,
    );
}

pub fn append_label(
    text: &mut MeshBuilder,
    font: &Font,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    color: [u8; 4],
    res: Scaled,
) {
    let label_width = font.string_width(label.as_bytes()) as f32;
    let text_x = x + (w / 2.0).floor() - (label_width / 2.0).floor();
    let text_y = y + (HEIGHT - Font::GLYPH_SIZE) / 2.0;
    gui::append_text_color(text, font, label.as_bytes(), text_x, text_y, color, res);
}

pub fn append(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    button: &Button,
    hovered: bool,
    res: Scaled,
) {
    append_background(bg, button.x, button.y, button.w, hover_state(button, hovered), res);
    let color = if !button.enabled {
        TEXT_DISABLED
    } else if hovered {
        TEXT_HOVER
    } else {
        TEXT_NORMAL
    };
    append_label(text, font, button.x, button.y, button.w, &button.label, color, res);
}
