//! PORT-STUB: `NetherGenerator`, extracted from `src/world/gen/NetherGenerator.zig`.
//!
//! Only what `generator.zig` uses is included: construction, seed bookkeeping,
//! the climate query and the shape pass (density field, block picking, surface
//! dressing). Cave carving and chunk decoration go through the same no-op
//! stubs as the overworld generator, and the fire/glowstone/mushroom decorators
//! are not ported.

use rosebed_block::block::Block;
use rosebed_core::world::generation::perlin_octaves::{
    Offset as PerlinOffset, PerlinOctaves, Scale as PerlinScale, Size as PerlinSize,
};
use rosebed_core::world::java_random::JavaRandom;
use rosebed_worldgen::climate::{GRID_SIZE, Sample};

use super::chunk::{Chunk, WIDTH};
use super::world::World;
use super::{GenResult, caves, density};

pub const TEMPERATURE: f64 = 1.0;
pub const HUMIDITY: f64 = 0.0;

const LAVA_LEVEL: u32 = 32;
const SURFACE_LEVEL: i32 = 64;

pub struct NetherGenerator {
    pub main_noise: PerlinOctaves,
    pub upper_noise: PerlinOctaves,
    pub blend_noise: PerlinOctaves,
    pub surface_noise: PerlinOctaves,
    pub depth_variation_noise: PerlinOctaves,
    pub scale_noise: PerlinOctaves,
    pub depth_noise: PerlinOctaves,
    pub rand: JavaRandom,
    pub world_seed: i64,
}

impl NetherGenerator {
    pub fn new(seed: i64) -> NetherGenerator {
        let mut rand = JavaRandom::new(seed);
        let main_noise = PerlinOctaves::new(&mut rand, 16);
        let upper_noise = PerlinOctaves::new(&mut rand, 16);
        let blend_noise = PerlinOctaves::new(&mut rand, 8);
        let surface_noise = PerlinOctaves::new(&mut rand, 4);
        let depth_variation_noise = PerlinOctaves::new(&mut rand, 4);
        let scale_noise = PerlinOctaves::new(&mut rand, 10);
        let depth_noise = PerlinOctaves::new(&mut rand, 16);
        NetherGenerator {
            main_noise,
            upper_noise,
            blend_noise,
            surface_noise,
            depth_variation_noise,
            scale_noise,
            depth_noise,
            rand: JavaRandom::new(seed),
            world_seed: seed,
        }
    }

    pub fn sample_climate(&self, _x: i32, _z: i32) -> Sample {
        Sample {
            temperature: [TEMPERATURE; GRID_SIZE * GRID_SIZE],
            humidity: [HUMIDITY; GRID_SIZE * GRID_SIZE],
        }
    }

    fn pillar_profile() -> [f64; density::SIZE_Y] {
        let mut out = [0.0f64; density::SIZE_Y];
        for (iy, entry) in out.iter_mut().enumerate() {
            *entry = (iy as f64 * std::f64::consts::PI * 6.0 / density::SIZE_Y as f64).cos() * 2.0;

            let mut edge: f64 = iy as f64;
            if iy > density::SIZE_Y / 2 {
                edge = (density::SIZE_Y - 1 - iy) as f64;
            }
            if edge < 4.0 {
                edge = 4.0 - edge;
                *entry -= edge * edge * edge * 10.0;
            }
        }
        out
    }

    fn compute_density_field(&self, out: &mut density::Field, x_offset: i32, z_offset: i32) {
        const XZ_SCALE: f64 = 684.412;
        const Y_SCALE: f64 = 2053.236;
        let fx: f64 = x_offset as f64;
        let fz: f64 = z_offset as f64;

        let mut blend_field = [0.0f64; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.blend_noise.generate(
            &mut blend_field,
            PerlinOffset { x: fx, y: 0.0, z: fz },
            PerlinSize {
                x: density::SIZE_X,
                y: density::SIZE_Y,
                z: density::SIZE_Z,
            },
            PerlinScale {
                x: XZ_SCALE / 80.0,
                y: Y_SCALE / 60.0,
                z: XZ_SCALE / 80.0,
            },
        );

        let mut main_field = [0.0f64; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.main_noise.generate(
            &mut main_field,
            PerlinOffset { x: fx, y: 0.0, z: fz },
            PerlinSize {
                x: density::SIZE_X,
                y: density::SIZE_Y,
                z: density::SIZE_Z,
            },
            PerlinScale {
                x: XZ_SCALE,
                y: Y_SCALE,
                z: XZ_SCALE,
            },
        );

        let mut upper_field = [0.0f64; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.upper_noise.generate(
            &mut upper_field,
            PerlinOffset { x: fx, y: 0.0, z: fz },
            PerlinSize {
                x: density::SIZE_X,
                y: density::SIZE_Y,
                z: density::SIZE_Z,
            },
            PerlinScale {
                x: XZ_SCALE,
                y: Y_SCALE,
                z: XZ_SCALE,
            },
        );

        let pillar = Self::pillar_profile();

        for ix in 0..density::SIZE_X {
            for iz in 0..density::SIZE_Z {
                for iy in 0..density::SIZE_Y {
                    let idx = density::index(ix, iz, iy);
                    let mut value =
                        density::blend(main_field[idx], upper_field[idx], blend_field[idx]);
                    value -= pillar[iy];

                    if iy > density::SIZE_Y - 4 {
                        let ramp: f32 = (iy - (density::SIZE_Y - 4)) as f32 / 3.0;
                        let t: f64 = ramp as f64;
                        value = value * (1.0 - t) + -10.0 * t;
                    }

                    out[idx] = value;
                }
            }
        }
    }

    pub fn generate_shape(&mut self, chunk: &mut Chunk) {
        self.rand.set_seed(
            (chunk.x as i64)
                .wrapping_mul(341873128712)
                .wrapping_add((chunk.z as i64).wrapping_mul(132897987541)),
        );

        for x in 0..WIDTH {
            for z in 0..WIDTH {
                chunk.set_climate(x as u32, z as u32, TEMPERATURE as f32, HUMIDITY as f32);
            }
        }

        let mut field: density::Field = [0.0; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.compute_density_field(
            &mut field,
            chunk.x * density::CELLS_XZ as i32,
            chunk.z * density::CELLS_XZ as i32,
        );

        density::fill(chunk, &field, NetherPicker);

        self.dress_surface(chunk);
        caves::carve(caves::Variant::Nether, chunk, chunk.x, chunk.z, self.world_seed);
    }

    fn dress_surface(&mut self, chunk: &mut Chunk) {
        let noise_scale = 1.0 / 32.0;
        let base_x: f64 = (chunk.x * 16) as f64;
        let base_z: f64 = (chunk.z * 16) as f64;

        let mut soul_field = [0.0f64; 256];
        self.surface_noise.generate(
            &mut soul_field,
            PerlinOffset { x: base_x, y: base_z, z: 0.0 },
            PerlinSize { x: 16, y: 16, z: 1 },
            PerlinScale { x: noise_scale, y: noise_scale, z: 1.0 },
        );

        let mut gravel_field = [0.0f64; 256];
        self.surface_noise.generate(
            &mut gravel_field,
            PerlinOffset { x: base_x, y: 109.0134, z: base_z },
            PerlinSize { x: 16, y: 1, z: 16 },
            PerlinScale { x: noise_scale, y: 1.0, z: noise_scale },
        );

        let mut depth_field = [0.0f64; 256];
        self.depth_variation_noise.generate(
            &mut depth_field,
            PerlinOffset { x: base_x, y: base_z, z: 0.0 },
            PerlinSize { x: 16, y: 16, z: 1 },
            PerlinScale { x: noise_scale * 2.0, y: noise_scale * 2.0, z: noise_scale * 2.0 },
        );

        for z in 0..16usize {
            for x in 0..16usize {
                let noise_index = x * 16 + z;
                let soulish = soul_field[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let gravelly = gravel_field[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let surface_depth: i32 = (depth_field[noise_index] / 3.0
                    + 3.0
                    + self.rand.next_double() * 0.25) as i32;

                let mut remaining_filler: i32 = -1;
                let mut top_block: Block = Block::netherrack;
                let mut filler_block: Block = Block::netherrack;

                for y in (0..=127i32).rev() {
                    if y >= 127 - self.rand.next_int_bound(5) {
                        chunk.set_block(x as u32, y as u32, z as u32, Block::bedrock);
                        continue;
                    }
                    if y <= self.rand.next_int_bound(5) {
                        chunk.set_block(x as u32, y as u32, z as u32, Block::bedrock);
                        continue;
                    }

                    let current = chunk.get_block(x as u32, y as u32, z as u32);
                    if current == Block::air {
                        remaining_filler = -1;
                        continue;
                    }
                    if current != Block::netherrack {
                        continue;
                    }

                    if remaining_filler == -1 {
                        if surface_depth <= 0 {
                            top_block = Block::air;
                            filler_block = Block::netherrack;
                        } else if y >= SURFACE_LEVEL - 4 && y <= SURFACE_LEVEL + 1 {
                            top_block = Block::netherrack;
                            filler_block = Block::netherrack;
                            if gravelly {
                                top_block = Block::gravel;
                                filler_block = Block::netherrack;
                            }
                            if soulish {
                                top_block = Block::soul_sand;
                                filler_block = Block::soul_sand;
                            }
                        }

                        if y < SURFACE_LEVEL && top_block == Block::air {
                            top_block = Block::stationary_lava;
                        }

                        remaining_filler = surface_depth;
                        let placed = if y >= SURFACE_LEVEL - 1 { top_block } else { filler_block };
                        chunk.set_block(x as u32, y as u32, z as u32, placed);
                    } else if remaining_filler > 0 {
                        remaining_filler -= 1;
                        chunk.set_block(x as u32, y as u32, z as u32, filler_block);
                    }
                }
            }
        }
    }

    pub fn decorate_chunk(
        &mut self,
        _world_map: &mut World,
        _chunk_x: i32,
        _chunk_z: i32,
    ) -> GenResult<()> {
        // PORT-STUB: lava springs, fire patches, glowstone clusters and the
        // mushroom rolls (with their RNG draws) are not ported.
        Ok(())
    }
}

struct NetherPicker;

impl density::Picker for NetherPicker {
    fn pick(&self, _bx: u32, by: u32, _bz: u32, value: f64) -> Block {
        if value > 0.0 {
            return Block::netherrack;
        }
        if by < LAVA_LEVEL {
            Block::stationary_lava
        } else {
            Block::air
        }
    }
}

impl super::world::ShapeGenerator for NetherGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        NetherGenerator::generate_shape(self, chunk);
    }
}
