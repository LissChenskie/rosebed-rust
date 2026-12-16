//! PORT-STUB: minimal stand-in for `src/render/Font.zig`.
//!
//! The glyph atlas texture lives on the GPU, so only the metrics the layouts
//! need are modelled here. `char_width` stays at zero until a real font
//! loader exists.

use super::atlas::Uv;

pub const GLYPH_SIZE: f32 = 8.0;
pub const GLYPH_DRAW_SIZE: f32 = 7.99;
pub const TEXTURE_SIZE: f32 = 128.0;
const COLS_PER_ROW: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Font {
        Font { char_width: [0; 256] }
    }
}

impl Font {
    pub fn string_width(&self, text: impl AsRef<[u8]>) -> u32 {
        text.as_ref()
            .iter()
            .map(|&c| u32::from(self.char_width[c as usize]))
            .sum()
    }
}

pub fn glyph_uv(c: u8) -> Uv {
    let col = (c as usize % COLS_PER_ROW) as f32;
    let row = (c as usize / COLS_PER_ROW) as f32;
    Uv {
        u0: col * GLYPH_SIZE / TEXTURE_SIZE,
        v0: row * GLYPH_SIZE / TEXTURE_SIZE,
        u1: (col * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
        v1: (row * GLYPH_SIZE + GLYPH_DRAW_SIZE) / TEXTURE_SIZE,
    }
}
