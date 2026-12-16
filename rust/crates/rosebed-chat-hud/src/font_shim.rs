// PORT-STUB: minimal local stand-in for `src/render/Font.zig`.
//
// The glyph atlas upload (`load`, `bind`, `deinit`) needs SDL3 and GL; only
// the metrics the chat/HUD/toast renderers use are extracted here, copied from
// the Zig original. The real `rosebed-font` port exists, but it keeps its own
// GL/SDL shims and this crate only needs the metrics subset, so the extraction
// stays local. It does implement the real `text_wrap` `Font` trait from
// `rosebed-render-gl` so the real wrapping code can measure it.

use rosebed_render_gl::text_wrap;

use crate::atlas_shim::Uv;

pub const GLYPH_SIZE: f32 = 8.0;
pub const GLYPH_DRAW_SIZE: f32 = 7.99;
pub const TEXTURE_SIZE: f32 = 128.0;
const COLS_PER_ROW: u8 = 16;

/// `Font`: the glyph atlas texture handle plus the advance of every byte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    /// `gl.uint` texture name.
    pub texture: u32,
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Self {
        Font {
            texture: 0,
            char_width: [0; 256],
        }
    }
}

impl Font {
    /// `Font.glyphUv`: the atlas rectangle of one glyph.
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

    /// `Font.stringWidth`: the sum of the per-byte advances.
    pub fn string_width(&self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[c as usize]);
        }
        total
    }
}

impl text_wrap::Font for Font {
    fn string_width(&self, text: &[u8]) -> u32 {
        // Method syntax resolves the inherent `Font::string_width` first, so
        // this is not recursive.
        self.string_width(text)
    }
}
