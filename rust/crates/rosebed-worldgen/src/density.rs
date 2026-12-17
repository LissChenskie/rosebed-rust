//! Port of `src/world/gen/density.zig`.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::Chunk;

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

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_chunk::chunk::VOLUME;

    #[test]
    fn blend_clamps_outside_the_unit_interval_and_interpolates_inside() {
        assert_eq!(blend(512.0, 1024.0, -20.0), 1.0);
        assert_eq!(blend(512.0, 1024.0, 20.0), 2.0);
        assert_eq!(blend(512.0, 1024.0, 0.0), 1.5);
    }

    #[test]
    fn index_is_xz_major_then_y() {
        assert_eq!(index(0, 0, 0), 0);
        assert_eq!(index(0, 0, 1), 1);
        assert_eq!(index(0, 1, 0), SIZE_Y);
        assert_eq!(index(1, 0, 0), SIZE_Z * SIZE_Y);
    }

    #[test]
    fn fill_writes_every_block_once_with_the_interpolated_value() {
        let mut chunk = Chunk::init(0, 0);
        let mut field = [0.0f64; SIZE_X * SIZE_Y * SIZE_Z];
        field.fill(8.0);

        fill(
            &mut chunk,
            &field,
            |_x: u32, _y: u32, _z: u32, value: f64| {
                assert_eq!(value, 8.0);
                Block::grass
            },
        );

        assert!(chunk.modified);
        let written = chunk
            .blocks
            .iter()
            .filter(|block| **block == Block::grass)
            .count();
        assert_eq!(written, VOLUME);
    }
}
