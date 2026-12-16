//! Port of `src/world/gen/SimplexOctaves.zig`.

use crate::world::generation::simplex_noise::{BatchOffset, BatchScale, BatchSize, SimplexNoise};
use crate::world::java_random::JavaRandom;

pub type Size = BatchSize;
pub type Offset = BatchOffset;
pub type Scale = BatchScale;

pub struct SimplexOctaves {
    pub generators: Vec<SimplexNoise>,
}

impl SimplexOctaves {
    pub fn new(rand: &mut JavaRandom, octaves: usize) -> SimplexOctaves {
        SimplexOctaves {
            generators: (0..octaves).map(|_| SimplexNoise::new(rand)).collect(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn generate(
        &self,
        out: &mut [f64],
        offset: Offset,
        size: Size,
        scale: Scale,
        frequency_persistence: f64,
        amplitude_persistence: f64,
    ) {
        out.fill(0.0);

        let x_scale = scale.x / 1.5;
        let y_scale = scale.y / 1.5;
        let mut freq_mult: f64 = 1.0;
        let mut amp_divisor: f64 = 1.0;
        for generator in &self.generators {
            generator.add_batch(
                out,
                offset,
                size,
                Scale {
                    x: x_scale * freq_mult,
                    y: y_scale * freq_mult,
                },
                0.55 / amp_divisor,
            );
            freq_mult *= frequency_persistence;
            amp_divisor *= amplitude_persistence;
        }
    }

    pub fn generate_default(
        &self,
        out: &mut [f64],
        offset: Offset,
        size: Size,
        scale: Scale,
        frequency_persistence: f64,
    ) {
        self.generate(out, offset, size, scale, frequency_persistence, 0.5);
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
    fn generate_default_matches_a_real_minecraft_simplex_octaves_seed_777_4_octaves() {
        let mut rand = JavaRandom::new(777);
        let generator = SimplexOctaves::new(&mut rand, 4);

        let mut out = [0.0f64; 16];
        generator.generate_default(
            &mut out,
            Offset { x: 10.0, y: 20.0 },
            Size { x: 4, y: 4 },
            Scale { x: 0.025, y: 0.025 },
            0.25,
        );

        let expected = [
            -0.2396670549214286,
            -0.23133092413737488,
            -0.22353621613738772,
            -0.2163362663282009,
            -0.27602004224555143,
            -0.2666886047712902,
            -0.25760539657844417,
            -0.24884075413803552,
            -0.3123206505239051,
            -0.30209895210553706,
            -0.29181183549138545,
            -0.2815451067198227,
            -0.3480508825931028,
            -0.33704804558259394,
            -0.3256499027215405,
            -0.313956137241191,
        ];
        for (e, v) in expected.iter().zip(out.iter()) {
            approx(*e, *v);
        }
    }

    #[test]
    fn generate_with_custom_persistence_matches_the_same_real_generator_second_call() {
        let mut rand = JavaRandom::new(777);
        let generator = SimplexOctaves::new(&mut rand, 4);

        let mut discard = [0.0f64; 16];
        generator.generate_default(
            &mut discard,
            Offset { x: 10.0, y: 20.0 },
            Size { x: 4, y: 4 },
            Scale { x: 0.025, y: 0.025 },
            0.25,
        );

        let mut out = [0.0f64; 9];
        generator.generate(
            &mut out,
            Offset { x: 10.0, y: 20.0 },
            Size { x: 3, y: 3 },
            Scale { x: 0.25, y: 0.25 },
            0.5882352941176471,
            0.5,
        );

        let expected = [
            0.17429145770567955,
            0.5096707432903411,
            0.6450440161283324,
            0.5567442351296987,
            1.0022362085807135,
            1.1970912264204645,
            1.0360861829820962,
            1.4625661975117232,
            1.6500785513169447,
        ];
        for (e, v) in expected.iter().zip(out.iter()) {
            approx(*e, *v);
        }
    }
}
