//! Port of `src/world/gen/NetherGenerator.zig`.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::generation::perlin_octaves::{
    Offset as PerlinOffset, PerlinOctaves, Scale as PerlinScale, Size as PerlinSize,
};
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::block::Block;
use crate::shim::caves;
use crate::shim::chunk::Chunk;
use crate::shim::climate::{GRID_SIZE, Sample};
use crate::shim::decorate;
use crate::shim::density;
use crate::shim::springs;
use crate::shim::world::{Generator, World};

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

    // `deinit` is omitted: dropping the struct releases the noise vectors.

    pub fn sample_climate(&self, _x: i32, _z: i32) -> Sample {
        Sample {
            temperature: [TEMPERATURE; GRID_SIZE * GRID_SIZE],
            humidity: [HUMIDITY; GRID_SIZE * GRID_SIZE],
        }
    }

    pub fn generate_shape(&mut self, chunk: &mut Chunk) {
        self.rand.set_seed(
            (chunk.x as i64)
                .wrapping_mul(341873128712)
                .wrapping_add((chunk.z as i64).wrapping_mul(132897987541)),
        );

        for x in 0..crate::shim::chunk::WIDTH {
            for z in 0..crate::shim::chunk::WIDTH {
                chunk.set_climate(x as u32, z as u32, TEMPERATURE as f32, HUMIDITY as f32);
            }
        }

        let mut field = [0.0f64; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.compute_density_field(
            &mut field,
            chunk.x * density::CELLS_XZ as i32,
            chunk.z * density::CELLS_XZ as i32,
        );

        density::fill(chunk, &field, NetherPicker);

        self.dress_surface(chunk);
        caves::carve(
            caves::Variant::Nether,
            chunk,
            chunk.x,
            chunk.z,
            self.world_seed,
        );
    }

    fn compute_density_field(&self, out: &mut density::Field, x_offset: i32, z_offset: i32) {
        const XZ_SCALE: f64 = 684.412;
        const Y_SCALE: f64 = 2053.236;
        let fx: f64 = x_offset as f64;
        let fz: f64 = z_offset as f64;

        let mut blend_field = [0.0f64; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.blend_noise.generate(
            &mut blend_field,
            PerlinOffset {
                x: fx,
                y: 0.0,
                z: fz,
            },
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
            PerlinOffset {
                x: fx,
                y: 0.0,
                z: fz,
            },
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
            PerlinOffset {
                x: fx,
                y: 0.0,
                z: fz,
            },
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

        let pillar = pillar_profile();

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

    fn dress_surface(&mut self, chunk: &mut Chunk) {
        const NOISE_SCALE: f64 = 1.0 / 32.0;
        let base_x: f64 = (chunk.x * 16) as f64;
        let base_z: f64 = (chunk.z * 16) as f64;

        let mut soul_field = [0.0f64; 256];
        self.surface_noise.generate(
            &mut soul_field,
            PerlinOffset {
                x: base_x,
                y: base_z,
                z: 0.0,
            },
            PerlinSize { x: 16, y: 16, z: 1 },
            PerlinScale {
                x: NOISE_SCALE,
                y: NOISE_SCALE,
                z: 1.0,
            },
        );

        let mut gravel_field = [0.0f64; 256];
        self.surface_noise.generate(
            &mut gravel_field,
            PerlinOffset {
                x: base_x,
                y: 109.0134,
                z: base_z,
            },
            PerlinSize { x: 16, y: 1, z: 16 },
            PerlinScale {
                x: NOISE_SCALE,
                y: 1.0,
                z: NOISE_SCALE,
            },
        );

        let mut depth_field = [0.0f64; 256];
        self.depth_variation_noise.generate(
            &mut depth_field,
            PerlinOffset {
                x: base_x,
                y: base_z,
                z: 0.0,
            },
            PerlinSize { x: 16, y: 16, z: 1 },
            PerlinScale {
                x: NOISE_SCALE * 2.0,
                y: NOISE_SCALE * 2.0,
                z: NOISE_SCALE * 2.0,
            },
        );

        for z in 0..16usize {
            for x in 0..16usize {
                let noise_index = x * 16 + z;
                let soulish = soul_field[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let gravelly = gravel_field[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let surface_depth: i32 =
                    (depth_field[noise_index] / 3.0 + 3.0 + self.rand.next_double() * 0.25) as i32;

                let mut remaining_filler: i32 = -1;
                let mut top_block: Block = Block::netherrack;
                let mut filler_block: Block = Block::netherrack;

                let mut y: i32 = 127;
                while y >= 0 {
                    if y >= 127 - self.rand.next_int_bound(5) {
                        chunk.set_block(x as u32, y as u32, z as u32, Block::bedrock);
                        y -= 1;
                        continue;
                    }
                    if y <= self.rand.next_int_bound(5) {
                        chunk.set_block(x as u32, y as u32, z as u32, Block::bedrock);
                        y -= 1;
                        continue;
                    }

                    let current = chunk.get_block(x as u32, y as u32, z as u32);
                    if current == Block::air {
                        remaining_filler = -1;
                        y -= 1;
                        continue;
                    }
                    if current != Block::netherrack {
                        y -= 1;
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
                        let placed = if y >= SURFACE_LEVEL - 1 {
                            top_block
                        } else {
                            filler_block
                        };
                        chunk.set_block(x as u32, y as u32, z as u32, placed);
                    } else if remaining_filler > 0 {
                        remaining_filler -= 1;
                        chunk.set_block(x as u32, y as u32, z as u32, filler_block);
                    }
                    y -= 1;
                }
            }
        }
    }

    pub fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32) {
        let base_x = chunk_x * 16;
        let base_z = chunk_z * 16;

        for _ in 0..8 {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(120) + 4;
            let z = base_z + self.rand.next_int_bound(16) + 8;
            springs::generate_hell(world, BlockPos::new(x, y, z), Block::flowing_lava);
        }

        let roll = self.rand.next_int_bound(10);
        let mut patches = self.rand.next_int_bound(roll + 1) + 1;
        for _ in 0..patches {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(120) + 4;
            let z = base_z + self.rand.next_int_bound(16) + 8;
            generate_fire_patch(world, &mut self.rand, BlockPos::new(x, y, z));
        }

        let roll = self.rand.next_int_bound(10);
        patches = self.rand.next_int_bound(roll + 1);
        for _ in 0..patches {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(120) + 4;
            let z = base_z + self.rand.next_int_bound(16) + 8;
            generate_glowstone_cluster(world, &mut self.rand, BlockPos::new(x, y, z));
        }

        for _ in 0..10 {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(128);
            let z = base_z + self.rand.next_int_bound(16) + 8;
            generate_glowstone_cluster(world, &mut self.rand, BlockPos::new(x, y, z));
        }

        // Both mushroom rolls are vanilla's nextInt(1): always 0, but they still
        // draw, so dropping the condition would shift every roll a neighbouring
        // chunk makes after it.
        if self.rand.next_int_bound(1) == 0 {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(128);
            let z = base_z + self.rand.next_int_bound(16) + 8;
            decorate::generate_flower_patch(
                world,
                &mut self.rand,
                BlockPos::new(x, y, z),
                Block::mushroom_brown,
                decorate::mushroom_can_stay_at,
            );
        }

        if self.rand.next_int_bound(1) == 0 {
            let x = base_x + self.rand.next_int_bound(16) + 8;
            let y = self.rand.next_int_bound(128);
            let z = base_z + self.rand.next_int_bound(16) + 8;
            decorate::generate_flower_patch(
                world,
                &mut self.rand,
                BlockPos::new(x, y, z),
                Block::mushroom_red,
                decorate::mushroom_can_stay_at,
            );
        }
    }
}

impl Generator for NetherGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        NetherGenerator::generate_shape(self, chunk);
    }

    fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32) {
        NetherGenerator::decorate_chunk(self, world, chunk_x, chunk_z);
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

fn generate_fire_patch(world: &mut World, rand: &mut JavaRandom, pos: BlockPos) {
    for _ in 0..64 {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if world.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        if world.get_block(BlockPos::new(wx, wy - 1, wz)) != Block::netherrack {
            continue;
        }
        world.set_block_with_notify(BlockPos::new(wx, wy, wz), Block::fire);
    }
}

const GLOWSTONE_SPREAD_ATTEMPTS: usize = 1500;

fn generate_glowstone_cluster(world: &mut World, rand: &mut JavaRandom, pos: BlockPos) {
    if world.get_block(pos) != Block::air {
        return;
    }
    if world.get_block(pos.offset(0, 1, 0)) != Block::netherrack {
        return;
    }

    world.set_block_with_notify(pos, Block::glowstone);

    for _ in 0..GLOWSTONE_SPREAD_ATTEMPTS {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y - rand.next_int_bound(12);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if world.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }

        let mut touching: u32 = 0;
        for (dx, dy, dz) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            if world.get_block(BlockPos::new(wx + dx, wy + dy, wz + dz)) == Block::glowstone {
                touching += 1;
            }
        }
        if touching != 1 {
            continue;
        }

        world.set_block_with_notify(BlockPos::new(wx, wy, wz), Block::glowstone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the chunk boxed: an 84 KB value moved through several
    /// temporaries overflows libtest's 2 MiB thread stack in debug builds.
    fn generated_chunk(seed: i64, chunk_x: i32, chunk_z: i32) -> (NetherGenerator, Box<Chunk>) {
        let mut generator = NetherGenerator::new(seed);
        let mut chunk = Box::new(Chunk::init(chunk_x, chunk_z));
        generator.generate_shape(&mut chunk);
        (generator, chunk)
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &byte in bytes {
            crc ^= byte as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn a_generated_chunk_matches_the_chunk_provider_hell_reference_block_for_block() {
        let (_generator, chunk) = generated_chunk(12345, 0, 0);

        let mut ids = [0u8; 16 * 16 * 128];
        let mut at: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..128u32 {
                    ids[at] = chunk.get_block(x, y, z).id();
                    at += 1;
                }
            }
        }

        assert_eq!(1303422068u32, crc32(&ids));
    }

    #[test]
    fn the_nether_is_sealed_by_bedrock_at_both_ends_jagged_on_the_inside_faces() {
        let (_generator, chunk) = generated_chunk(777, 2, -3);

        let mut lowest_ceiling: u32 = 127;
        let mut highest_floor: u32 = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                assert_eq!(Block::bedrock, chunk.get_block(x, 0, z));
                assert_eq!(Block::bedrock, chunk.get_block(x, 127, z));

                let mut floor: u32 = 0;
                for y in 0..8u32 {
                    if chunk.get_block(x, y, z) == Block::bedrock {
                        floor = y;
                    }
                }
                let mut ceiling: u32 = 127;
                let mut y: u32 = 127;
                while y > 119 {
                    if chunk.get_block(x, y, z) == Block::bedrock {
                        ceiling = y;
                    }
                    y -= 1;
                }
                assert!(floor <= 4, "floor = {floor}");
                assert!(ceiling >= 123, "ceiling = {ceiling}");
                lowest_ceiling = lowest_ceiling.min(ceiling);
                highest_floor = highest_floor.max(floor);
            }
        }
        assert!(highest_floor > 0);
        assert!(lowest_ceiling < 127);
    }

    #[test]
    fn the_nether_is_netherrack_over_a_lava_sea_with_no_overworld_stone_or_water() {
        let (_generator, chunk) = generated_chunk(4242, 0, 0);

        let mut netherrack: usize = 0;
        let mut lava: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..128u32 {
                    let id = chunk.get_block(x, y, z);
                    assert_ne!(Block::stone, id);
                    assert_ne!(Block::stationary_water, id);
                    assert!(id != Block::dirt && id != Block::grass);
                    if id == Block::netherrack {
                        netherrack += 1;
                    }
                    if id == Block::stationary_lava {
                        lava += 1;
                        assert!(y < LAVA_LEVEL, "lava at y = {y}");
                    }
                }
            }
        }
        assert!(netherrack > 0);
        assert!(lava > 0);
    }

    #[test]
    fn the_same_seed_and_chunk_position_generate_the_same_nether() {
        let (_first_generator, first) = generated_chunk(55, -4, 9);
        let (_second_generator, second) = generated_chunk(55, -4, 9);

        for x in 0..16u32 {
            for y in 0..128u32 {
                for z in 0..16u32 {
                    assert_eq!(first.get_block(x, y, z), second.get_block(x, y, z));
                }
            }
        }
    }

    #[test]
    fn every_nether_column_reads_as_the_hot_dry_climate_world_chunk_manager_hell_reports() {
        let (generator, chunk) = generated_chunk(3, 0, 0);

        for x in 0..16u32 {
            for z in 0..16u32 {
                assert_eq!(1.0f32, chunk.get_temperature(x, z));
                assert_eq!(0.0f32, chunk.get_humidity(x, z));
            }
        }

        let sample = generator.sample_climate(0, 0);
        assert_eq!(1.0f64, sample.temperature[0]);
        assert_eq!(0.0f64, sample.humidity[0]);
    }

    fn netherrack_ceiling() -> World {
        let mut w = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        for y in 60..70u32 {
                            chunk.set_block(x, y, z, Block::netherrack);
                        }
                    }
                }
            }
        }
        w
    }

    #[test]
    fn a_glowstone_cluster_hangs_from_a_netherrack_ceiling_and_spreads_downwards() {
        let mut w = netherrack_ceiling();

        let mut rand = JavaRandom::new(7);
        generate_glowstone_cluster(&mut w, &mut rand, BlockPos::new(8, 59, 8));

        assert_eq!(Block::glowstone, w.get_block(BlockPos::new(8, 59, 8)));

        let mut hanging: usize = 0;
        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 47..60i32 {
                    if w.get_block(BlockPos::new(x, y, z)) == Block::glowstone {
                        hanging += 1;
                    }
                }
            }
        }
        assert!(hanging > 1);
    }

    #[test]
    fn a_glowstone_cluster_needs_air_under_netherrack_to_start() {
        let mut w = netherrack_ceiling();
        w.set_block(BlockPos::new(8, 59, 8), Block::netherrack);

        let mut rand = JavaRandom::new(7);
        generate_glowstone_cluster(&mut w, &mut rand, BlockPos::new(8, 59, 8));
        assert_eq!(Block::netherrack, w.get_block(BlockPos::new(8, 59, 8)));

        let mut open = netherrack_ceiling();
        open.set_block(BlockPos::new(8, 70, 8), Block::air);
        generate_glowstone_cluster(&mut open, &mut rand, BlockPos::new(8, 70, 8));
        assert_eq!(Block::air, open.get_block(BlockPos::new(8, 70, 8)));
    }

    #[test]
    fn fire_settles_on_netherrack_and_nowhere_else() {
        let mut w = World::new();
        w.create_chunk(0, 0);
        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..16u32 {
                for z in 0..16u32 {
                    chunk.set_block(
                        x,
                        50,
                        z,
                        if x < 8 {
                            Block::netherrack
                        } else {
                            Block::soul_sand
                        },
                    );
                }
            }
        }

        let mut rand = JavaRandom::new(11);
        generate_fire_patch(&mut w, &mut rand, BlockPos::new(8, 51, 8));

        let mut lit: usize = 0;
        for x in 0..16i32 {
            for z in 0..16i32 {
                if w.get_block(BlockPos::new(x, 51, z)) != Block::fire {
                    continue;
                }
                lit += 1;
                assert_eq!(Block::netherrack, w.get_block(BlockPos::new(x, 50, z)));
            }
        }
        assert!(lit > 0);
    }

    /// rosebed-core keeps `JavaRandom`'s 48-bit seed private; recover it from
    /// the derived `Debug` output so the tests can compare it as the original
    /// compares `rand.seed`.
    fn seed_of(rand: &JavaRandom) -> i64 {
        let text = format!("{rand:?}");
        let start = text
            .find("seed: ")
            .expect("JavaRandom's Debug output shows its seed")
            + "seed: ".len();
        let rest = &text[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '-'))
            .unwrap_or(rest.len());
        rest[..end].parse().expect("the seed is an integer")
    }

    #[test]
    fn decorating_a_nether_chunk_carries_the_generator_rng_on_as_chunk_provider_hell_does() {
        let mut generator = NetherGenerator::new(12345);

        let mut w = World::new();
        w.get_or_generate_chunk(&mut generator, 0, 0);
        let after_shape = generator.rand.clone();

        generator.decorate_chunk(&mut w, 0, 0);
        assert_ne!(seed_of(&generator.rand), seed_of(&after_shape));

        let mut replay = NetherGenerator::new(12345);
        let mut replay_world = World::new();
        replay_world.get_or_generate_chunk(&mut replay, 0, 0);
        assert_eq!(seed_of(&after_shape), seed_of(&replay.rand));
    }

    #[test]
    fn a_nether_world_generates_and_decorates_through_the_world_seam() {
        let mut generator = NetherGenerator::new(2024);

        let mut w = World::new();
        w.ensure_decorated(&mut generator, 0, 0);

        assert!(w.is_decorated(0, 0));
        assert_eq!(Block::bedrock, w.get_block(BlockPos::new(8, 0, 8)));
        assert_eq!(Block::bedrock, w.get_block(BlockPos::new(8, 127, 8)));
    }
}
