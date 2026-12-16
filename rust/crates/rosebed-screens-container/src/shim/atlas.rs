//! PORT-STUB: stands in for `src/render/Atlas.zig`.
//!
//! The atlas is a GL texture plus a free-tile bitset; the container screens
//! only pass one around as a draw target. `tile_uv` is the real math, kept
//! because it is pure.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    /// The GL texture name; binding is a no-op outside rosebed-render-gl.
    pub texture: u32,
}

impl Atlas {
    pub fn bind(&self) {}
}

pub const TILES_PER_ROW: usize = 16;
pub const TILE_PIXELS: usize = 16;
pub const TILE_COUNT: usize = TILES_PER_ROW * TILES_PER_ROW;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

pub fn tile_uv(index: u8) -> Uv {
    let tile_size: f32 = 1.0 / TILES_PER_ROW as f32;
    let col = (index as usize % TILES_PER_ROW) as f32;
    let row = (index as usize / TILES_PER_ROW) as f32;
    Uv {
        u0: col * tile_size,
        v0: row * tile_size,
        u1: (col + 1.0) * tile_size,
        v1: (row + 1.0) * tile_size,
    }
}
