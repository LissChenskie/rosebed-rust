//! Port of `src/world/gen/Climate.zig`.

use rosebed_core::world::generation::simplex_octaves::{Offset, Scale, SimplexOctaves, Size};
use rosebed_core::world::java_random::JavaRandom;

use crate::biome::{self, Biome};

pub const GRID_SIZE: usize = 16;

pub struct Climate {
    pub temperature_noise: SimplexOctaves,
    pub humidity_noise: SimplexOctaves,
    pub blend_noise: SimplexOctaves,
}

impl Climate {
    pub fn new(world_seed: i64) -> Climate {
        let mut temperature_rand = JavaRandom::new(world_seed.wrapping_mul(9871));
        let mut humidity_rand = JavaRandom::new(world_seed.wrapping_mul(39811));
        let mut blend_rand = JavaRandom::new(world_seed.wrapping_mul(543321));
        Climate {
            temperature_noise: SimplexOctaves::new(&mut temperature_rand, 4),
            humidity_noise: SimplexOctaves::new(&mut humidity_rand, 4),
            blend_noise: SimplexOctaves::new(&mut blend_rand, 2),
        }
    }

    fn generate<const SIZE: usize>(
        &self,
        x_offset: i32,
        z_offset: i32,
        temperature_out: &mut [f64],
        humidity_out: &mut [f64],
    ) {
        let fx = x_offset as f64;
        let fz = z_offset as f64;

        let temperature_scale: f64 = 0.025f32 as f64;
        let humidity_scale: f64 = 0.05f32 as f64;
        self.temperature_noise.generate_default(
            temperature_out,
            Offset { x: fx, y: fz },
            Size { x: SIZE, y: SIZE },
            Scale {
                x: temperature_scale,
                y: temperature_scale,
            },
            0.25,
        );
        self.humidity_noise.generate_default(
            humidity_out,
            Offset { x: fx, y: fz },
            Size { x: SIZE, y: SIZE },
            Scale {
                x: humidity_scale,
                y: humidity_scale,
            },
            1.0 / 3.0,
        );

        let mut blend = vec![0.0f64; SIZE * SIZE];
        self.blend_noise.generate_default(
            &mut blend,
            Offset { x: fx, y: fz },
            Size { x: SIZE, y: SIZE },
            Scale { x: 0.25, y: 0.25 },
            0.5882352941176471,
        );

        for i in 0..SIZE * SIZE {
            let blended = blend[i] * 1.1 + 0.5;

            let mut temperature = (temperature_out[i] * 0.15 + 0.7) * 0.99 + blended * 0.01;
            temperature = 1.0 - (1.0 - temperature) * (1.0 - temperature);
            temperature = temperature.clamp(0.0, 1.0);

            let mut humidity = (humidity_out[i] * 0.15 + 0.5) * 0.998 + blended * 0.002;
            humidity = humidity.clamp(0.0, 1.0);

            temperature_out[i] = temperature;
            humidity_out[i] = humidity;
        }
    }

    pub fn sample(&self, x_offset: i32, z_offset: i32) -> Sample {
        let mut result = Sample {
            temperature: [0.0; GRID_SIZE * GRID_SIZE],
            humidity: [0.0; GRID_SIZE * GRID_SIZE],
        };
        self.generate::<GRID_SIZE>(
            x_offset,
            z_offset,
            &mut result.temperature,
            &mut result.humidity,
        );
        result
    }

    pub fn temperature_at(&self, x: i32, z: i32) -> f64 {
        let mut temperature = [0.0f64; 1];
        let mut humidity = [0.0f64; 1];
        self.generate::<1>(x, z, &mut temperature, &mut humidity);
        temperature[0]
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Biome {
        let mut temperature = [0.0f64; 1];
        let mut humidity = [0.0f64; 1];
        self.generate::<1>(x, z, &mut temperature, &mut humidity);
        biome::classify(temperature[0], humidity[0])
    }
}

pub struct Sample {
    pub temperature: [f64; GRID_SIZE * GRID_SIZE],
    pub humidity: [f64; GRID_SIZE * GRID_SIZE],
}

impl Sample {
    pub fn biome_at(&self, x: usize, z: usize) -> Biome {
        let i = x * GRID_SIZE + z;
        biome::classify(self.temperature[i], self.humidity[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_produces_climate_values_in_range_and_varies_across_a_chunk() {
        let climate = Climate::new(1);

        let s = climate.sample(0, 0);
        for t in s.temperature {
            assert!(t >= 0.0 && t <= 1.0);
        }
        for h in s.humidity {
            assert!(h >= 0.0 && h <= 1.0);
        }

        let mut any_different = false;
        for i in 1..GRID_SIZE * GRID_SIZE {
            if s.temperature[i] != s.temperature[0] || s.humidity[i] != s.humidity[0] {
                any_different = true;
            }
        }
        assert!(any_different);
    }

    #[test]
    fn different_world_seeds_produce_different_climate() {
        let climate_a = Climate::new(1);
        let climate_b = Climate::new(2);

        let sample_a = climate_a.sample(0, 0);
        let sample_b = climate_b.sample(0, 0);
        assert!(sample_a.temperature[0] != sample_b.temperature[0]);
    }
}
