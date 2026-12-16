//! PORT-STUB: minimal `Font` shim, extracted from `src/render/Font.zig`.
//!
//! The glyph atlas is uploaded through gl, which is not ported, so `Font`
//! keeps only the texture name and the per-character advance table. The
//! metrics, glyph UVs and `stringWidth` are the parts these screens read.

#![allow(non_upper_case_globals)]

use super::atlas::Uv;
use super::gl::{self, Gl};

/// `Font.glyph_size`.
pub const glyph_size: f32 = 8.0;
/// `Font.glyph_draw_size`.
pub const glyph_draw_size: f32 = 7.99;
/// `Font.texture_size`.
pub const texture_size: f32 = 128.0;
/// `Font.cols_per_row`.
const COLS_PER_ROW: u8 = 16;

/// PORT-STUB: subset of `Font`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    /// `texture: gl.uint`.
    pub texture: u32,
    pub char_width: [u8; 256],
}

impl Default for Font {
    fn default() -> Font {
        Font {
            texture: 0,
            char_width: [0; 256],
        }
    }
}

impl Font {
    /// `Font.bind`.
    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.texture);
    }

    /// `Font.stringWidth`.
    pub fn string_width(&self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[c as usize]);
        }
        total
    }
}

/// `Font.glyphUv`.
pub fn glyph_uv(c: u8) -> Uv {
    let col = f32::from(c % COLS_PER_ROW);
    let row = f32::from(c / COLS_PER_ROW);
    Uv {
        u0: col * glyph_size / texture_size,
        v0: row * glyph_size / texture_size,
        u1: (col * glyph_size + glyph_draw_size) / texture_size,
        v1: (row * glyph_size + glyph_draw_size) / texture_size,
    }
}
