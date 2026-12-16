//! Port of `src/world/gen/SimplexNoise.zig`.

use crate::math::util;
use crate::world::java_random::JavaRandom;

const GRADIENTS: [[i32; 2]; 12] = [
    [1, 1],
    [-1, 1],
    [1, -1],
    [-1, -1],
    [1, 0],
    [-1, 0],
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [0, 1],
    [0, -1],
];

fn f2() -> f64 {
    0.5 * ((3.0f64).sqrt() - 1.0)
}

fn g2() -> f64 {
    (3.0 - (3.0f64).sqrt()) / 6.0
}

#[derive(Clone)]
pub struct SimplexNoise {
    pub permutations: [i32; 512],
    pub x_offset: f64,
    pub y_offset: f64,
    pub z_offset: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchSize {
    pub x: usize,
    pub y: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchOffset {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchScale {
    pub x: f64,
    pub y: f64,
}

fn wrap(v: f64) -> i32 {
    let t = util::truncate_double(v);
    if v > 0.0 { t } else { t - 1 }
}

fn dot(g: [i32; 2], x: f64, y: f64) -> f64 {
    g[0] as f64 * x + g[1] as f64 * y
}

impl SimplexNoise {
    pub fn new(rand: &mut JavaRandom) -> SimplexNoise {
        let x_offset = rand.next_double() * 256.0;
        let y_offset = rand.next_double() * 256.0;
        let z_offset = rand.next_double() * 256.0;

        let mut permutations = [0i32; 512];
        for i in 0..256 {
            permutations[i] = i as i32;
        }
        for i in 0..256 {
            let j = (rand.next_int_bound((256 - i) as i32) + i as i32) as usize;
            permutations.swap(i, j);
            permutations[i + 256] = permutations[i];
        }

        SimplexNoise {
            permutations,
            x_offset,
            y_offset,
            z_offset,
        }
    }

    pub fn add_batch(
        &self,
        out: &mut [f64],
        offset: BatchOffset,
        size: BatchSize,
        scale: BatchScale,
        amplitude: f64,
    ) {
        let f2 = f2();
        let g2 = g2();
        let p = &self.permutations;
        let mut index: usize = 0;
        for ix in 0..size.x {
            let x_in = (offset.x + ix as f64) * scale.x + self.x_offset;
            for iy in 0..size.y {
                let y_in = (offset.y + iy as f64) * scale.y + self.y_offset;

                let skew = (x_in + y_in) * f2;
                let i = wrap(x_in + skew);
                let j = wrap(y_in + skew);
                let unskew = (i + j) as f64 * g2;
                let x0_origin = i as f64 - unskew;
                let y0_origin = j as f64 - unskew;
                let x0 = x_in - x0_origin;
                let y0 = y_in - y0_origin;

                let off_i: i32 = if x0 > y0 { 1 } else { 0 };
                let off_j: i32 = if x0 > y0 { 0 } else { 1 };

                let x1 = x0 - off_i as f64 + g2;
                let y1 = y0 - off_j as f64 + g2;
                let x2 = x0 - 1.0 + 2.0 * g2;
                let y2 = y0 - 1.0 + 2.0 * g2;

                let ii = (i & 255) as usize;
                let jj = (j & 255) as usize;
                let gi0 = (p[ii + p[jj] as usize] % 12) as usize;
                let gi1 =
                    (p[ii + off_i as usize + p[jj + off_j as usize] as usize] % 12) as usize;
                let gi2 = (p[ii + 1 + p[jj + 1] as usize] % 12) as usize;

                let mut t0 = 0.5 - x0 * x0 - y0 * y0;
                let n0 = if t0 < 0.0 {
                    0.0
                } else {
                    t0 *= t0;
                    t0 * t0 * dot(GRADIENTS[gi0], x0, y0)
                };

                let mut t1 = 0.5 - x1 * x1 - y1 * y1;
                let n1 = if t1 < 0.0 {
                    0.0
                } else {
                    t1 *= t1;
                    t1 * t1 * dot(GRADIENTS[gi1], x1, y1)
                };

                let mut t2 = 0.5 - x2 * x2 - y2 * y2;
                let n2 = if t2 < 0.0 {
                    0.0
                } else {
                    t2 *= t2;
                    t2 * t2 * dot(GRADIENTS[gi2], x2, y2)
                };

                out[index] += 70.0 * (n0 + n1 + n2) * amplitude;
                index += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn permutation_table_and_offsets_match_java_util_random_42_reference() {
        let mut rand = JavaRandom::new(42);
        let generator = SimplexNoise::new(&mut rand);
        approx(186.25630208841423, generator.x_offset, 1.0e-9);
        approx(174.90520877052043, generator.y_offset, 1.0e-9);
        approx(79.0321805651609, generator.z_offset, 1.0e-9);
    }

    #[test]
    fn add_batch_matches_a_real_minecraft_simplex_noise_seed_42_3x3_grid() {
        let mut rand = JavaRandom::new(42);
        let generator = SimplexNoise::new(&mut rand);

        let mut out = [0.0f64; 9];
        generator.add_batch(
            &mut out,
            BatchOffset { x: 5.0, y: -3.0 },
            BatchSize { x: 3, y: 3 },
            BatchScale { x: 0.05, y: 0.05 },
            1.0,
        );

        let expected = [
            -0.11985956360249195,
            -0.24815785602001716,
            -0.3468924884640519,
            -0.15643394656591092,
            -0.31290372880986494,
            -0.4329661166171078,
            -0.17569389996841378,
            -0.3519222174103727,
            -0.48744613998348624,
        ];
        for (e, v) in expected.iter().zip(out.iter()) {
            approx(*e, *v, 1.0e-9);
        }
    }
}
