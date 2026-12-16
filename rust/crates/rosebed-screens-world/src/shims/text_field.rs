//! PORT-STUB: minimal local stand-in for `src/render/text_field.zig`.
//!
//! Extracted whole: the field state machine is pure text handling, so the
//! create-world and multiplayer forms can keep using it unchanged.

use crate::shims::font::{self, Font};
use crate::shims::gui::{self, Scaled};
use crate::shims::mesh_builder::MeshBuilder;

pub const HEIGHT: f32 = 20.0;
pub const MAX_LENGTH: usize = 128;
pub const CURSOR_BLINK_TICKS: u32 = 6;

const BORDER_COLOR: [u8; 4] = [160, 160, 160, 255];
const FILL_COLOR: [u8; 4] = [0, 0, 0, 255];
const TEXT_COLOR: [u8; 4] = [224, 224, 224, 255];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    #[default]
    Name,
    Address,
}

impl Charset {
    pub fn limit(self) -> usize {
        match self {
            Charset::Name => 32,
            Charset::Address => 128,
        }
    }

    pub fn allows(self, c: u8) -> bool {
        match self {
            Charset::Name => is_allowed(c),
            // PORT-STUB: `chat.isAllowed` from `src/render/chat.zig`.
            Charset::Address => c >= 32 && c < 127 && c != b'`',
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

pub fn contains(rect: Rect, gx: f32, gy: f32) -> bool {
    gx >= rect.x && gx < rect.x + rect.w && gy >= rect.y && gy < rect.y + HEIGHT
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    pub buffer: [u8; MAX_LENGTH],
    pub len: usize,
    pub focused: bool,
    pub blink: u32,
    pub charset: Charset,
}

impl Default for TextField {
    fn default() -> TextField {
        TextField {
            // PORT-STUB: Zig leaves `buffer` undefined; Rust has no
            // uninitialized array here, and only `[..len]` is ever read.
            buffer: [0; MAX_LENGTH],
            len: 0,
            focused: false,
            blink: 0,
            charset: Charset::Name,
        }
    }
}

impl TextField {
    pub fn text(&self) -> &[u8] {
        &self.buffer[..self.len]
    }

    pub fn set_text(&mut self, value: &[u8]) {
        self.len = value.len().min(self.charset.limit());
        self.buffer[..self.len].copy_from_slice(&value[..self.len]);
    }

    pub fn insert(&mut self, value: &[u8]) {
        for &c in value {
            if self.len == self.charset.limit() {
                return;
            }
            if !self.charset.allows(c) {
                continue;
            }
            self.buffer[self.len] = c;
            self.len += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.len > 0 {
            self.len -= 1;
        }
    }

    pub fn tick(&mut self) {
        self.blink = self.blink.wrapping_add(1);
    }

    fn cursor_visible(&self) -> bool {
        self.focused && (self.blink / CURSOR_BLINK_TICKS) % 2 == 0
    }
}

pub fn is_allowed(c: u8) -> bool {
    c >= 32 && c < 127 && c != b'/' && c != b'\\' && c != b'"' && c != b':'
}

pub fn append(
    background: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: &Font,
    field: &TextField,
    rect: Rect,
    res: Scaled,
) {
    gui::append_rect_color(
        background,
        rect.x - 1.0,
        rect.y - 1.0,
        rect.w + 2.0,
        HEIGHT + 2.0,
        gui::OPAQUE_TEXEL,
        BORDER_COLOR,
        res,
    );
    gui::append_rect_color(
        background,
        rect.x,
        rect.y,
        rect.w,
        HEIGHT,
        gui::OPAQUE_TEXEL,
        FILL_COLOR,
        res,
    );

    let mut shown = [0u8; MAX_LENGTH + 1];
    let content = field.text();
    shown[..content.len()].copy_from_slice(content);
    let mut shown_len = content.len();
    if field.cursor_visible() && shown_len < shown.len() {
        shown[shown_len] = b'_';
        shown_len += 1;
    }

    gui::append_text_color(
        text_mesh,
        font,
        &shown[..shown_len],
        rect.x + 4.0,
        rect.y + (HEIGHT - font::GLYPH_SIZE) / 2.0,
        TEXT_COLOR,
        res,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_blinks_only_while_the_field_is_focused() {
        let mut field = TextField::default();
        assert!(!field.cursor_visible());

        field.focused = true;
        assert!(field.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            field.tick();
        }
        assert!(!field.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            field.tick();
        }
        assert!(field.cursor_visible());
    }
}
