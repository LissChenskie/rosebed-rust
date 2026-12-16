//! PORT-STUB: stands in for `src/render/Atlas.zig`.
//!
//! Only `tileUv` is extracted: the atlas texture itself lives behind OpenGL
//! and is not needed to build meshes.

pub const TILES_PER_ROW: u8 = 16;
pub const TILE_PIXELS: u8 = 16;
pub const TILE_COUNT: usize = TILES_PER_ROW as usize * TILES_PER_ROW as usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

pub fn tile_uv(index: u8) -> Uv {
    let tile_size: f32 = 1.0 / f32::from(TILES_PER_ROW);
    let col: f32 = f32::from(index % TILES_PER_ROW);
    let row: f32 = f32::from(index / TILES_PER_ROW);
    Uv {
        u0: col * tile_size,
        v0: row * tile_size,
        u1: (col + 1.0) * tile_size,
        v1: (row + 1.0) * tile_size,
    }
}
