//! Port of `src/world/gen/PerlinOctaves.zig`.

use crate::world::generation::perlin_noise::{BatchOffset, BatchScale, BatchSize, PerlinNoise};
use crate::world::java_random::JavaRandom;

pub type Size = BatchSize;
pub type Offset = BatchOffset;
pub type Scale = BatchScale;

pub struct PerlinOctaves {
    pub generators: Vec<PerlinNoise>,
}

impl PerlinOctaves {
    pub fn new(rand: &mut JavaRandom, octaves: usize) -> PerlinOctaves {
        PerlinOctaves {
            generators: (0..octaves).map(|_| PerlinNoise::new(rand)).collect(),
        }
    }

    pub fn generate(&self, out: &mut [f64], offset: Offset, size: Size, scale: Scale) {
        out.fill(0.0);

        let mut amplitude: f64 = 1.0;
        for generator in &self.generators {
            generator.add_batch(
                out,
                offset,
                size,
                Scale {
                    x: scale.x * amplitude,
                    y: scale.y * amplitude,
                    z: scale.z * amplitude,
                },
                amplitude,
            );
            amplitude /= 2.0;
        }
    }

    pub fn sample_point_2d(&self, x: f64, z: f64) -> f64 {
        let mut total: f64 = 0.0;
        let mut frequency: f64 = 1.0;
        for generator in &self.generators {
            total += generator.noise(x * frequency, z * frequency, 0.0) / frequency;
            frequency /= 2.0;
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64) {
        assert!(
            (expected - actual).abs() < 1.0e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn matches_a_real_minecraft_perlin_octaves_seed_999_4_octaves_2d_grid() {
        let mut rand = JavaRandom::new(999);
        let generator = PerlinOctaves::new(&mut rand, 4);

        let mut out = [0.0f64; 9];
        generator.generate(
            &mut out,
            Offset {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            Size { x: 3, y: 1, z: 3 },
            Scale {
                x: 0.5,
                y: 1.0,
                z: 0.5,
            },
        );

        let expected = [
            -2.3476111711921055,
            -2.073983024344857,
            -1.248488154380864,
            -2.0104567690882815,
            -1.1038516965238554,
            -0.2925834261411864,
            -1.2302402996403607,
            -0.39842265849835323,
            0.14175092962260183,
        ];
        for (e, v) in expected.iter().zip(out.iter()) {
            approx(*e, *v);
        }
    }

    #[test]
    fn matches_a_real_minecraft_perlin_octaves_seed_999_4_octaves_3d_grid() {
        let mut rand = JavaRandom::new(999);
        let generator = PerlinOctaves::new(&mut rand, 4);

        let mut discard = [0.0f64; 9];
        generator.generate(
            &mut discard,
            Offset {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            Size { x: 3, y: 1, z: 3 },
            Scale {
                x: 0.5,
                y: 1.0,
                z: 0.5,
            },
        );

        let mut out = [0.0f64; 8];
        generator.generate(
            &mut out,
            Offset {
                x: 5.0,
                y: 10.0,
                z: -3.0,
            },
            Size { x: 2, y: 2, z: 2 },
            Scale {
                x: 0.25,
                y: 0.3,
                z: 0.25,
            },
        );

        let expected = [
            2.6572896182133023,
            2.9316832555096046,
            2.17116530373257,
            2.445437800358423,
            2.874732399704451,
            3.2362426127460093,
            2.350706744324838,
            2.711174597052445,
        ];
        for (e, v) in expected.iter().zip(out.iter()) {
            approx(*e, *v);
        }
    }
}
