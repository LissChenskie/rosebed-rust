//! PORT-STUB: stands in for `src/render/item_lighting.zig`.
//!
//! Only `Lit` and `orientOf` are needed by the inventory preview; `orientOf`
//! is the original's column-major transpose, kept exactly.

use rosebed_core::math::Mat4;

pub const UNROTATED: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub orient: [[f32; 3]; 3],
    pub material: [u8; 4],
}

impl Default for Lit {
    fn default() -> Self {
        Lit {
            orient: UNROTATED,
            material: [255, 255, 255, 255],
        }
    }
}

pub fn orient_of(matrix: Mat4) -> [[f32; 3]; 3] {
    let mut orient = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for col in 0..3 {
            orient[row][col] = matrix.m[col * 4 + row];
        }
    }
    orient
}
