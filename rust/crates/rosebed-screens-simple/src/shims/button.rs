//! PORT-STUB: minimal `button` shim, extracted from `src/render/button.zig`.
//!
//! The geometry (`contains`, background quad placement, label centring) is
//! ported exactly; drawing goes through the `gui` shim.

#![allow(non_upper_case_globals)]

use rosebed_render_core::mesh_builder::MeshBuilder;

use super::font::{self, Font};
use super::gui::{self, Scaled};

/// `button.height`.
pub const height: f32 = 20.0;
/// `button.text_normal`.
pub const text_normal: [u8; 4] = [224, 224, 224, 255];
/// `button.text_hover`.
pub const text_hover: [u8; 4] = [255, 255, 160, 255];
/// `button.text_disabled`.
pub const text_disabled: [u8; 4] = [160, 160, 160, 255];

/// `button.Button`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button<'a> {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub label: &'a [u8],
    pub enabled: bool,
}

/// `button.contains`.
pub fn contains(button: &Button<'_>, gx: f32, gy: f32) -> bool {
    gx >= button.x && gx < button.x + button.w && gy >= button.y && gy < button.y + height
}

/// `button.hoverState`.
fn hover_state(button: &Button<'_>, hovered: bool) -> f32 {
    if !button.enabled {
        return 0.0;
    }
    if hovered {
        return 2.0;
    }
    1.0
}

/// `button.appendBackground`.
pub fn append_background(
    bg: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    state: f32,
    res: Scaled,
) {
    const tex_row: f32 = 46.0;
    const gui_texture_size: f32 = 256.0;
    let row = tex_row + state * height;
    let half = w / 2.0;
    gui::append_rect(
        bg,
        x,
        y,
        half,
        height,
        gui::pixel_uv(0.0, row, half, height, gui_texture_size, gui_texture_size),
        res,
    );
    gui::append_rect(
        bg,
        x + half,
        y,
        half,
        height,
        gui::pixel_uv(
            200.0 - half,
            row,
            half,
            height,
            gui_texture_size,
            gui_texture_size,
        ),
        res,
    );
}

/// `button.appendLabel`.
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
    let text_y = y + (height - font::glyph_size) / 2.0;
    gui::append_text_color(text, font, label, text_x, text_y, color, res);
}

/// `button.append`.
pub fn append(
    bg: &mut MeshBuilder,
    text: &mut MeshBuilder,
    font: &Font,
    button: &Button<'_>,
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
        text_disabled
    } else if hovered {
        text_hover
    } else {
        text_normal
    };
    append_label(text, font, button.x, button.y, button.w, button.label, color, res);
}
