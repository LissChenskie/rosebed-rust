// PORT-STUB: minimal `Font` shim, extracted from `src/render/Font.zig`.
// The screens only measure text and emit glyph quads; the glyph atlas texture
// and the pixel-scanning loader stay in the unported Font.

use crate::shims::atlas::Uv;
use crate::shims::gui::Bind;

const COLS_PER_ROW: u8 = 16;

#[derive(Clone, Debug)]
pub struct Font {
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Font {
        // The real table is scanned from the glyph atlas at load time; the
        // shim uses the classic fixed 6px advance (4px for a space).
        let mut char_width = [6u8; 256];
        char_width[usize::from(b' ')] = 4;
        Font { char_width }
    }
}

impl Font {
    /// `Font.glyph_size`.
    pub const GLYPH_SIZE: f32 = 8.0;
    /// `Font.glyph_draw_size`.
    pub const GLYPH_DRAW_SIZE: f32 = 7.99;
    /// `Font.texture_size`.
    pub const TEXTURE_SIZE: f32 = 128.0;

    pub fn string_width(&self, text: &[u8]) -> u32 {
        text.iter()
            .map(|&c| u32::from(self.char_width[usize::from(c)]))
            .sum()
    }

    /// `Font.glyphUv`: the cell of the 16x16 glyph grid, inset to the drawn
    /// glyph size.
    pub fn glyph_uv(c: u8) -> Uv {
        let col = f32::from(c % COLS_PER_ROW);
        let row = f32::from(c / COLS_PER_ROW);
        Uv {
            u0: col * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            v0: row * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            u1: (col * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
            v1: (row * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
        }
    }
}

impl Bind for Font {
    fn bind(&self) {}
}
