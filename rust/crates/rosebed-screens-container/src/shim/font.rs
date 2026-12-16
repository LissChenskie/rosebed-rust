//! PORT-STUB: stands in for `src/render/Font.zig`.
//!
//! The glyph atlas and per-character widths are scanned from the font texture
//! when it loads; none of that is ported here, so `char_width` defaults to
//! zero. `glyph_uv` and `string_width` are the original's math over those
//! fields.

use crate::shim::atlas::Uv;

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Self {
        Font {
            char_width: [0; 256],
        }
    }
}

const COLS_PER_ROW: usize = 16;

impl Font {
    pub const GLYPH_SIZE: f32 = 8.0;
    pub const GLYPH_DRAW_SIZE: f32 = 7.99;
    pub const TEXTURE_SIZE: f32 = 128.0;

    pub fn bind(&self) {}

    pub fn glyph_uv(c: u8) -> Uv {
        let col = (c as usize % COLS_PER_ROW) as f32;
        let row = (c as usize / COLS_PER_ROW) as f32;
        Uv {
            u0: col * Font::GLYPH_SIZE / Font::TEXTURE_SIZE,
            v0: row * Font::GLYPH_SIZE / Font::TEXTURE_SIZE,
            u1: (col * Font::GLYPH_SIZE + Font::GLYPH_DRAW_SIZE) / Font::TEXTURE_SIZE,
            v1: (row * Font::GLYPH_SIZE + Font::GLYPH_DRAW_SIZE) / Font::TEXTURE_SIZE,
        }
    }

    pub fn string_width(&self, text: &str) -> u32 {
        let mut total: u32 = 0;
        for c in text.bytes() {
            total += self.char_width[c as usize] as u32;
        }
        total
    }
}
