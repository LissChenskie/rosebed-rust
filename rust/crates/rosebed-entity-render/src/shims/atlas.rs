//! PORT-STUB: stands in for `src/render/Atlas.zig`.
//!
//! Only the tile address math is needed by the entity renderer; the texture
//! upload and mip machinery is omitted. `tile_uv` is copied from the original.

#![allow(dead_code)]
pub const tiles_per_row: u8 = 16;
pub const tile_pixels: u8 = 16;
pub const tile_count: u16 = tiles_per_row as u16 * tiles_per_row as u16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

pub fn tile_uv(index: u8) -> Uv {
    let tile_size: f32 = 1.0 / tiles_per_row as f32;
    let col: f32 = (index % tiles_per_row) as f32;
    let row: f32 = (index / tiles_per_row) as f32;
    Uv {
        u0: col * tile_size,
        v0: row * tile_size,
        u1: (col + 1.0) * tile_size,
        v1: (row + 1.0) * tile_size,
    }
}
