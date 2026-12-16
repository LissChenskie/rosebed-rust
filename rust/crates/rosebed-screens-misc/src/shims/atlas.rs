// PORT-STUB: minimal `Atlas` shim, extracted from `src/render/Atlas.zig`.
// The screens only carry UVs and opaque texture handles around; the real port
// owns the GL texture, the free-tile bookkeeping and mip generation.

use crate::shims::gui::Bind;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

pub const TILES_PER_ROW: u8 = 16;

pub fn tile_uv(index: u8) -> Uv {
    let tile_size: f32 = 1.0 / f32::from(TILES_PER_ROW);
    let col = f32::from(index % TILES_PER_ROW);
    let row = f32::from(index / TILES_PER_ROW);
    Uv {
        u0: col * tile_size,
        v0: row * tile_size,
        u1: (col + 1.0) * tile_size,
        v1: (row + 1.0) * tile_size,
    }
}

/// Opaque stand-in for `Atlas`: something `drawTexturedMesh` can bind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Atlas;

impl Bind for Atlas {
    fn bind(&self) {}
}
