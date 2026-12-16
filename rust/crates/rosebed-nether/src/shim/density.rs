//! PORT-STUB: `density.zig`, extracted from `src/world/gen/density.zig`.
//!
//! Ported in full because `NetherGenerator` builds its density field with it.

use crate::shim::block::Block;
use crate::shim::chunk::Chunk;

pub const SIZE_X: usize = 5;
pub const SIZE_Y: usize = 17;
pub const SIZE_Z: usize = 5;
pub const CELLS_XZ: usize = 4;
pub const CELLS_Y: usize = 16;

pub type Field = [f64; SIZE_X * SIZE_Y * SIZE_Z];

pub fn index(ix: usize, iz: usize, iy: usize) -> usize {
    (ix * SIZE_Z + iz) * SIZE_Y + iy
}

pub fn blend(main_value: f64, upper_value: f64, blend_value: f64) -> f64 {
    let lower = main_value / 512.0;
    let upper = upper_value / 512.0;
    let t = (blend_value / 10.0 + 1.0) / 2.0;

    if t < 0.0 {
        return lower;
    }
    if t > 1.0 {
        return upper;
    }
    lower + (upper - lower) * t
}

pub trait Picker {
    fn pick(&self, x: u32, y: u32, z: u32, value: f64) -> Block;
}

pub fn fill<P: Picker>(chunk: &mut Chunk, field: &Field, picker: P) {
    for cx in 0..CELLS_XZ {
        for cz in 0..CELLS_XZ {
            for cy in 0..CELLS_Y {
                let mut corner_x0z0 = field[index(cx, cz, cy)];
                let mut corner_x0z1 = field[index(cx, cz + 1, cy)];
                let mut corner_x1z0 = field[index(cx + 1, cz, cy)];
                let mut corner_x1z1 = field[index(cx + 1, cz + 1, cy)];
                let step_x0z0 = (field[index(cx, cz, cy + 1)] - corner_x0z0) / 8.0;
                let step_x0z1 = (field[index(cx, cz + 1, cy + 1)] - corner_x0z1) / 8.0;
                let step_x1z0 = (field[index(cx + 1, cz, cy + 1)] - corner_x1z0) / 8.0;
                let step_x1z1 = (field[index(cx + 1, cz + 1, cy + 1)] - corner_x1z1) / 8.0;

                for sub_y in 0..8 {
                    let mut edge_z0 = corner_x0z0;
                    let mut edge_z1 = corner_x0z1;
                    let step_edge_z0 = (corner_x1z0 - corner_x0z0) / 4.0;
                    let step_edge_z1 = (corner_x1z1 - corner_x0z1) / 4.0;

                    for sub_x in 0..4 {
                        let bx: u32 = (cx * 4 + sub_x) as u32;
                        let by: u32 = (cy * 8 + sub_y) as u32;
                        let mut value = edge_z0;
                        let step_value = (edge_z1 - edge_z0) / 4.0;

                        for sub_z in 0..4 {
                            let bz: u32 = (cz * 4 + sub_z) as u32;
                            chunk.set_block(bx, by, bz, picker.pick(bx, by, bz, value));
                            value += step_value;
                        }

                        edge_z0 += step_edge_z0;
                        edge_z1 += step_edge_z1;
                    }

                    corner_x0z0 += step_x0z0;
                    corner_x0z1 += step_x0z1;
                    corner_x1z0 += step_x1z0;
                    corner_x1z1 += step_x1z1;
                }
            }
        }
    }
}
