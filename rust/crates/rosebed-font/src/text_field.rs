//! Port of `src/render/text_field.zig`.
//!
//! The real `MeshBuilder` and `Uv` come from `rosebed-render-core` and
//! `rosebed-atlas`, and `Font` is this crate's own. The gui helpers the widget
//! draws through (and the one chat predicate the address charset uses) stay
//! local adapters, marked `PORT-STUB:` with the reason each cannot be
//! imported: their real ports live in `rosebed-gui` and `rosebed-chat-hud`,
//! and both crates depend on this one, so importing them here would be a
//! package cycle.

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::font::{Font, Uv};

pub const HEIGHT: f32 = 20.0;
pub const MAX_LENGTH: usize = 128;
pub const CURSOR_BLINK_TICKS: u32 = 6;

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
            Charset::Address => chat_is_allowed(c),
        }
    }
}

const BORDER_COLOR: [u8; 4] = [160, 160, 160, 255];
const FILL_COLOR: [u8; 4] = [0, 0, 0, 255];
const TEXT_COLOR: [u8; 4] = [224, 224, 224, 255];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

pub fn contains(rect: Rect, gx: f32, gy: f32) -> bool {
    gx >= rect.x && gx < rect.x + rect.w && gy >= rect.y && gy < rect.y + HEIGHT
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextField {
    /// Zig leaves this `undefined`; Rust starts it zeroed.
    pub buffer: [u8; MAX_LENGTH],
    pub len: usize,
    pub focused: bool,
    pub blink: u32,
    pub charset: Charset,
}

impl Default for TextField {
    fn default() -> TextField {
        TextField {
            buffer: [0; MAX_LENGTH],
            len: 0,
            focused: false,
            blink: 0,
            charset: Charset::default(),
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

// PORT-STUB: `chat.isAllowed` from `src/render/chat.zig`. The render-side
// port is `rosebed_chat_hud::chat::is_allowed`, but `rosebed-chat-hud`
// depends on this crate (`font_shim` re-exports this `Font`), so importing it
// here would be a package cycle. The server keeps its own private copy for
// packet validation (`chat_allowed` in `rosebed-server`'s session module),
// and `rosebed-block` has no chat rules. `Charset::Address` only uses this.
fn chat_is_allowed(c: u8) -> bool {
    c >= 32 && c < 127 && c != b'`'
}

// PORT-STUB: the gui helpers below (`Scaled`, `OPAQUE_TEXEL`, `to_ndc`,
// `append_rect_color`, `shadow_color` and `append_text_color`) are
// `rosebed_gui::gui`'s. That crate depends on `rosebed-font` (it renders with
// this crate's `Font`), so importing it here would be a package cycle. The
// local copies mirror the current gui implementations; the tests below pin
// `to_ndc` and `shadow_color`, and `append` exercises the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scaled {
    pub factor: f32,
    pub ortho_width: f32,
    pub ortho_height: f32,
    pub width: f32,
    pub height: f32,
}

/// `gui.gui_texture_size`.
const GUI_TEXTURE_SIZE: f32 = 256.0;

// PORT-STUB: `gui.opaque_texel`, the single fully opaque texel of the gui
// texture used to draw solid rectangles. `rosebed-gui` depends on this crate,
// so it cannot be imported here.
pub const OPAQUE_TEXEL: Uv = Uv {
    u0: 201.5 / GUI_TEXTURE_SIZE,
    v0: 65.5 / GUI_TEXTURE_SIZE,
    u1: 201.5 / GUI_TEXTURE_SIZE,
    v1: 65.5 / GUI_TEXTURE_SIZE,
};

// PORT-STUB: `gui.toNdc`. `rosebed-gui` depends on this crate, so it cannot be
// imported here.
pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

// PORT-STUB: `gui.appendRectColor`. `rosebed-gui` depends on this crate, so
// it cannot be imported here. The Zig original returns `!void` because of
// allocator errors; `rosebed-render-core`'s `MeshBuilder` owns its buffers, so
// the only possible failure disappears.
pub fn append_rect_color(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    color: [u8; 4],
    res: Scaled,
) {
    let tl = to_ndc(x, y, res);
    let tr = to_ndc(x + w, y, res);
    let br = to_ndc(x + w, y + h, res);
    let bl = to_ndc(x, y + h, res);
    mesh.quad(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        [
            [uv.u0, uv.v0],
            [uv.u1, uv.v0],
            [uv.u1, uv.v1],
            [uv.u0, uv.v1],
        ],
        color,
    );
}

// PORT-STUB: `gui.shadowColor`. `rosebed-gui` depends on this crate, so it
// cannot be imported here.
pub fn shadow_color(color: [u8; 4]) -> [u8; 4] {
    [
        (color[0] & 0xFC) >> 2,
        (color[1] & 0xFC) >> 2,
        (color[2] & 0xFC) >> 2,
        color[3],
    ]
}

fn append_glyphs(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let mut cursor = x;
    for &c in text {
        append_rect_color(
            mesh,
            cursor,
            y,
            Font::GLYPH_DRAW_SIZE,
            Font::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[usize::from(c)]);
    }
}

// PORT-STUB: `gui.appendTextColor`: a one-pixel shadow pass, then the text.
// `rosebed-gui` depends on this crate, so it cannot be imported here.
pub fn append_text_color(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), res);
    append_glyphs(mesh, font, text, x, y, color, res);
}

/// `text_field.append`: the border and fill rectangles plus the field's text
/// with a blinking cursor.
pub fn append(
    background: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: &Font,
    field: &TextField,
    rect: Rect,
    res: Scaled,
) {
    append_rect_color(
        background,
        rect.x - 1.0,
        rect.y - 1.0,
        rect.w + 2.0,
        HEIGHT + 2.0,
        OPAQUE_TEXEL,
        BORDER_COLOR,
        res,
    );
    append_rect_color(
        background,
        rect.x,
        rect.y,
        rect.w,
        HEIGHT,
        OPAQUE_TEXEL,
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

    append_text_color(
        text_mesh,
        font,
        &shown[..shown_len],
        rect.x + 4.0,
        rect.y + (HEIGHT - Font::GLYPH_SIZE) / 2.0,
        TEXT_COLOR,
        res,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_font() -> Font {
        Font {
            texture: 0,
            char_width: [6; 256],
        }
    }

    fn test_res() -> Scaled {
        Scaled {
            factor: 1.0,
            ortho_width: 854.0,
            ortho_height: 480.0,
            width: 854.0,
            height: 480.0,
        }
    }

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

    #[test]
    fn insert_skips_disallowed_characters_and_stops_at_the_charset_limit() {
        let mut field = TextField::default();
        field.insert(b"ab/c:d\\e\"f");
        assert_eq!(b"abcdef", field.text());

        let mut name = TextField::default();
        name.charset = Charset::Name;
        name.insert(&[b'x'; 40]);
        assert_eq!(32, name.len);

        let mut address = TextField::default();
        address.charset = Charset::Address;
        address.insert(&[b'y'; MAX_LENGTH + 10]);
        assert_eq!(MAX_LENGTH, address.len);
    }

    #[test]
    fn the_address_charset_only_rejects_the_backtick() {
        assert!(!Charset::Address.allows(b'`'));
        assert!(Charset::Address.allows(b'/'));
        assert!(Charset::Address.allows(b':'));
        assert!(!Charset::Name.allows(b'/'));
        assert!(!Charset::Name.allows(b'\\'));
        assert!(!Charset::Name.allows(b'"'));
        assert!(!Charset::Name.allows(b':'));
    }

    #[test]
    fn set_text_clips_to_the_charset_limit_without_filtering() {
        let mut field = TextField::default();
        field.charset = Charset::Name;
        field.set_text(b"this string is definitely longer than thirty-two bytes");
        assert_eq!(32, field.len);
        assert_eq!(b"this string is definitely longer", field.text());

        let mut address = TextField::default();
        address.charset = Charset::Address;
        address.set_text(&[b'y'; MAX_LENGTH + 5]);
        assert_eq!(MAX_LENGTH, address.len);
    }

    #[test]
    fn backspace_removes_one_byte_and_stops_at_empty() {
        let mut field = TextField::default();
        field.insert(b"ab");
        field.backspace();
        assert_eq!(b"a", field.text());
        field.backspace();
        field.backspace();
        assert_eq!(b"", field.text());
    }

    #[test]
    fn contains_is_half_open_on_both_axes() {
        let rect = Rect {
            x: 2.0,
            y: 3.0,
            w: 10.0,
        };
        assert!(contains(rect, 2.0, 3.0));
        assert!(contains(rect, 11.9, 22.9));
        assert!(!contains(rect, 12.0, 3.0));
        assert!(!contains(rect, 2.0, 23.0));
    }

    #[test]
    fn to_ndc_maps_the_ortho_corners_to_clip_space() {
        let res = test_res();
        assert_eq!([-1.0, 1.0], to_ndc(0.0, 0.0, res));
        assert_eq!([1.0, -1.0], to_ndc(res.ortho_width, res.ortho_height, res));
        assert_eq!(
            [0.0, 0.0],
            to_ndc(res.ortho_width / 2.0, res.ortho_height / 2.0, res)
        );
    }

    #[test]
    fn shadow_color_matches_render_strings_rgb_and_0xfcfcfc_shifted_by_2() {
        let cases: [(u32, [u8; 3]); 6] = [
            (16776960, [63, 63, 0]),
            (16777215, [63, 63, 63]),
            (14737632, [56, 56, 56]),
            (16777120, [63, 63, 40]),
            (10526880, [40, 40, 40]),
            (5263440, [20, 20, 20]),
        ];
        for (rgb, want) in cases {
            let packed_shadow = (rgb & 16579836) >> 2;
            let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
            let got = shadow_color(color);
            assert_eq!((packed_shadow >> 16) as u8, got[0]);
            assert_eq!((packed_shadow >> 8) as u8, got[1]);
            assert_eq!(packed_shadow as u8, got[2]);
            assert_eq!(want, [got[0], got[1], got[2]]);
            assert_eq!(255, got[3]);
        }
    }

    #[test]
    fn append_draws_a_border_a_fill_and_the_visible_text() {
        let font = test_font();
        let res = test_res();
        let rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 100.0,
        };

        let mut field = TextField::default();
        let mut background = MeshBuilder::default();
        let mut text = MeshBuilder::default();
        append(&mut background, &mut text, &font, &field, rect, res);
        assert_eq!(8, background.vertices.len());
        assert_eq!(0, text.vertices.len());

        field.focused = true;
        field.insert(b"hi");
        let mut background = MeshBuilder::default();
        let mut text = MeshBuilder::default();
        append(&mut background, &mut text, &font, &field, rect, res);
        assert_eq!(8, background.vertices.len());
        // "hi_" as a shadow pass and a normal pass: six quads.
        assert_eq!(4 * 3 * 2, text.vertices.len());
    }
}
