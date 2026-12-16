//! PORT-STUB: minimal stand-in for `src/render/Atlas.zig`.
//!
//! Only the UV helpers the screens use are kept; loading, filtering and tile
//! bookkeeping need a GL context and are not modelled.

pub const TILES_PER_ROW: usize = 16;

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
