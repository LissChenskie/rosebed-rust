//! PORT-STUB: stands in for `src/render/Font.zig`.
//!
//! Only the metrics the sign renderer reads are extracted: the per-character
//! widths, `stringWidth`, and `glyphUv`. The OpenGL texture handle and the
//! PNG loading path stay in the real file.

use crate::shims::atlas::Uv;

pub const GLYPH_SIZE: f32 = 8.0;
pub const GLYPH_DRAW_SIZE: f32 = 7.99;
pub const TEXTURE_SIZE: f32 = 128.0;
const COLS_PER_ROW: u8 = 16;

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub char_width: [u8; 256],
}

impl Font {
    pub fn string_width(self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[c as usize]);
        }
        total
    }

    pub fn glyph_uv(c: u8) -> Uv {
        let col: f32 = f32::from(c % COLS_PER_ROW);
        let row: f32 = f32::from(c / COLS_PER_ROW);
        Uv {
            u0: col * GLYPH_SIZE / TEXTURE_SIZE,
            v0: row * GLYPH_SIZE / TEXTURE_SIZE,
            u1: (col * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
            v1: (row * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
        }
    }
}
