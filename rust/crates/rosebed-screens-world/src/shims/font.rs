//! PORT-STUB: minimal local stand-in for `src/render/Font.zig`.
//!
//! Extracted: the glyph metrics, the glyph UV lookup and the string width that
//! the gui helpers use for text layout. The texture handle and the
//! per-character width scan belong to the unported asset/GL pipeline.

use crate::shims::atlas::Uv;

pub const GLYPH_SIZE: f32 = 8.0;
pub const GLYPH_DRAW_SIZE: f32 = 7.99;
pub const TEXTURE_SIZE: f32 = 128.0;
const COLS_PER_ROW: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Font {
        // PORT-STUB: the real widths are scanned from the font texture, which
        // belongs to the unported asset/GL pipeline. 6 is the width of most
        // glyphs in the default font.
        Font {
            char_width: [6; 256],
        }
    }
}

impl Font {
    pub fn glyph_uv(c: u8) -> Uv {
        let col = f32::from(c % COLS_PER_ROW);
        let row = f32::from(c / COLS_PER_ROW);
        Uv {
            u0: col * GLYPH_SIZE / TEXTURE_SIZE,
            v0: row * GLYPH_SIZE / TEXTURE_SIZE,
            u1: (col * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
            v1: (row * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
        }
    }

    pub fn string_width(&self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[usize::from(c)]);
        }
        total
    }
}
