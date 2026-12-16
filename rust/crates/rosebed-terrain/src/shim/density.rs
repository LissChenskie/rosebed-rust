//! PORT-STUB: the `density.zig` seam.
//!
//! The grid constants, `index` and `blend` come from the real rosebed-worldgen
//! port. `fill` is re-implemented here because the worldgen port's `Chunk` shim
//! carries its own reduced `Block` enum and cannot hold the full block registry
//! this crate writes; the loop is copied from `src/world/gen/density.zig`
//! operation for operation.

use rosebed_block::block::Block;

pub use rosebed_worldgen::density::{CELLS_XZ, CELLS_Y, Field, SIZE_X, SIZE_Y, SIZE_Z, blend, index};

use super::chunk::Chunk;

pub trait Picker {
    fn pick(&self, x: u32, y: u32, z: u32, value: f64) -> Block;
}

impl<F> Picker for F
where
    F: Fn(u32, u32, u32, f64) -> Block,
{
    fn pick(&self, x: u32, y: u32, z: u32, value: f64) -> Block {
        self(x, y, z, value)
    }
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
