//! Port of `src/world/gen/TerrainGenerator.zig`.

use rosebed_block::block::{Block, Material};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::generation::perlin_octaves::{
    Offset as PerlinOffset, PerlinOctaves, Scale as PerlinScale, Size as PerlinSize,
};
use rosebed_core::world::java_random::JavaRandom;
use rosebed_worldgen::climate::{Climate, GRID_SIZE, Sample};

use crate::shim::chunk::{Chunk, WIDTH};
use crate::shim::world::{ShapeGenerator, World};
use crate::shim::{GenResult, caves, decorate, density, dungeons, lakes, springs};

const SEA_LEVEL: i32 = 64;
const CLIMATE_DOWNSAMPLE_STEP: usize = GRID_SIZE / density::SIZE_X;

pub struct TerrainGenerator {
    pub main_noise: PerlinOctaves,
    pub upper_noise: PerlinOctaves,
    pub blend_noise: PerlinOctaves,
    pub surface_noise: PerlinOctaves,
    pub depth_variation_noise: PerlinOctaves,
    pub scale_noise: PerlinOctaves,
    pub depth_noise: PerlinOctaves,
    pub tree_noise: PerlinOctaves,
    pub climate: Climate,
    pub world_seed: i64,
}

impl TerrainGenerator {
    pub fn new(seed: i64) -> TerrainGenerator {
        let mut rand = JavaRandom::new(seed);
        let main_noise = PerlinOctaves::new(&mut rand, 16);
        let upper_noise = PerlinOctaves::new(&mut rand, 16);
        let blend_noise = PerlinOctaves::new(&mut rand, 8);
        let surface_noise = PerlinOctaves::new(&mut rand, 4);
        let depth_variation_noise = PerlinOctaves::new(&mut rand, 4);
        let scale_noise = PerlinOctaves::new(&mut rand, 10);
        let depth_noise = PerlinOctaves::new(&mut rand, 16);
        let tree_noise = PerlinOctaves::new(&mut rand, 8);
        TerrainGenerator {
            main_noise,
            upper_noise,
            blend_noise,
            surface_noise,
            depth_variation_noise,
            scale_noise,
            depth_noise,
            tree_noise,
            climate: Climate::new(seed),
            world_seed: seed,
        }
    }

    pub fn sample_climate(&self, x: i32, z: i32) -> Sample {
        self.climate.sample(x, z)
    }

    fn compute_density_field(
        &self,
        out: &mut density::Field,
        x_offset: i32,
        z_offset: i32,
        climate_sample: &Sample,
    ) {
        const XZ_SCALE: f64 = 684.412;
        let fx: f64 = x_offset as f64;
        let fz: f64 = z_offset as f64;

        let mut scale_field = [0.0f64; density::SIZE_X * density::SIZE_Z];
        self.scale_noise.generate(
            &mut scale_field,
            PerlinOffset { x: fx, y: 0.0, z: fz },
            PerlinSize {
                x: density::SIZE_X,
                y: 1,
                z: density::SIZE_Z,
            },
            PerlinScale { x: 1.121, y: 1.0, z: 1.121 },
        );

        let mut depth_field = [0.0f64; density::SIZE_X * density::SIZE_Z];
        self.depth_noise.generate(
            &mut depth_field,
            PerlinOffset { x: fx, y: 0.0, z: fz },
            PerlinSize {
                x: density::SIZE_X,
                y: 1,
                z: density::SIZE_Z,
            },
            PerlinScale { x: 200.0, y: 1.0, z: 200.0 },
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
                y: XZ_SCALE,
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
                y: XZ_SCALE,
                z: XZ_SCALE,
            },
        );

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
                y: XZ_SCALE / 160.0,
                z: XZ_SCALE / 80.0,
            },
        );

        for ix in 0..density::SIZE_X {
            for iz in 0..density::SIZE_Z {
                let col = ix * density::SIZE_Z + iz;
                let sample_x = ix * CLIMATE_DOWNSAMPLE_STEP + CLIMATE_DOWNSAMPLE_STEP / 2;
                let sample_z = iz * CLIMATE_DOWNSAMPLE_STEP + CLIMATE_DOWNSAMPLE_STEP / 2;
                let climate_idx = sample_x * GRID_SIZE + sample_z;
                let temperature = climate_sample.temperature[climate_idx];
                let humidity = climate_sample.humidity[climate_idx];

                let mut scale = (scale_field[col] + 256.0) / 512.0;
                let mut weight: f64 = 1.0 - humidity * temperature;
                weight *= weight;
                weight *= weight;
                weight = 1.0 - weight;
                scale *= weight;
                if scale > 1.0 {
                    scale = 1.0;
                }

                let mut depth = depth_field[col] / 8000.0;
                if depth < 0.0 {
                    depth = -depth * 0.3;
                }
                depth = depth * 3.0 - 2.0;
                if depth < 0.0 {
                    depth /= 2.0;
                    if depth < -1.0 {
                        depth = -1.0;
                    }
                    depth /= 1.4;
                    depth /= 2.0;
                    scale = 0.0;
                } else {
                    if depth > 1.0 {
                        depth = 1.0;
                    }
                    depth /= 8.0;
                }
                if scale < 0.0 {
                    scale = 0.0;
                }
                scale += 0.5;
                depth = depth * density::SIZE_Y as f64 / 16.0;
                let target_height = density::SIZE_Y as f64 / 2.0 + depth * 4.0;

                for iy in 0..density::SIZE_Y {
                    let mut falloff = (iy as f64 - target_height) * 12.0 / scale;
                    if falloff < 0.0 {
                        falloff *= 4.0;
                    }

                    let idx = density::index(ix, iz, iy);
                    let mut value = density::blend(
                        main_field[idx],
                        upper_field[idx],
                        blend_field[idx],
                    );
                    value -= falloff;

                    if iy > density::SIZE_Y - 4 {
                        let t: f64 = (iy - (density::SIZE_Y - 4)) as f64 / 3.0;
                        value = value * (1.0 - t) + -10.0 * t;
                    }

                    out[idx] = value;
                }
            }
        }
    }

    pub fn generate_shape(&self, chunk: &mut Chunk) {
        let chunk_x = chunk.x;
        let chunk_z = chunk.z;
        let climate_sample = self
            .climate
            .sample(chunk_x * GRID_SIZE as i32, chunk_z * GRID_SIZE as i32);

        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let i = x * GRID_SIZE + z;
                chunk.set_climate(
                    x as u32,
                    z as u32,
                    climate_sample.temperature[i] as f32,
                    climate_sample.humidity[i] as f32,
                );
            }
        }

        let mut field: density::Field =
            [0.0; density::SIZE_X * density::SIZE_Y * density::SIZE_Z];
        self.compute_density_field(
            &mut field,
            chunk_x * density::CELLS_XZ as i32,
            chunk_z * density::CELLS_XZ as i32,
            &climate_sample,
        );

        density::fill(chunk, &field, Picker { climate: &climate_sample });

        self.dress_surface(chunk, &climate_sample);
        caves::carve(caves::Variant::Overworld, chunk, chunk_x, chunk_z, self.world_seed);
    }

    pub fn decorate_chunk(
        &self,
        world_map: &mut World,
        chunk_x: i32,
        chunk_z: i32,
    ) -> GenResult<()> {
        let surface_biome = self
            .climate
            .biome_at(chunk_x * 16 + 16, chunk_z * 16 + 16);

        let mut decorate_rand = JavaRandom::new(self.world_seed);
        let mult_x = (decorate_rand.next_long() / 2)
            .wrapping_mul(2)
            .wrapping_add(1);
        let mult_z = (decorate_rand.next_long() / 2)
            .wrapping_mul(2)
            .wrapping_add(1);
        let decorate_seed = ((chunk_x as i64)
            .wrapping_mul(mult_x)
            .wrapping_add((chunk_z as i64).wrapping_mul(mult_z)))
            ^ self.world_seed;
        decorate_rand.set_seed(decorate_seed);

        let base_x = chunk_x * 16;
        let base_z = chunk_z * 16;

        if decorate_rand.next_int_bound(4) == 0 {
            let x = base_x + decorate_rand.next_int_bound(16) + 8;
            let y = decorate_rand.next_int_bound(128);
            let z = base_z + decorate_rand.next_int_bound(16) + 8;
            lakes::generate(
                world_map,
                &mut decorate_rand,
                x,
                y,
                z,
                Block::stationary_water,
            );
        }

        if decorate_rand.next_int_bound(8) == 0 {
            let x = base_x + decorate_rand.next_int_bound(16) + 8;
            let bound = decorate_rand.next_int_bound(120) + 8;
            let y = decorate_rand.next_int_bound(bound);
            let z = base_z + decorate_rand.next_int_bound(16) + 8;
            if y < 64 || decorate_rand.next_int_bound(10) == 0 {
                lakes::generate(
                    world_map,
                    &mut decorate_rand,
                    x,
                    y,
                    z,
                    Block::stationary_lava,
                );
            }
        }

        for _ in 0..8 {
            let x = base_x + decorate_rand.next_int_bound(16) + 8;
            let y = decorate_rand.next_int_bound(128);
            let z = base_z + decorate_rand.next_int_bound(16) + 8;
            dungeons::generate(world_map, &mut decorate_rand, BlockPos::new(x, y, z))?;
        }

        decorate::generate_clay_patches(world_map, chunk_x, chunk_z, &mut decorate_rand);
        decorate::generate_ore_veins(world_map, chunk_x, chunk_z, &mut decorate_rand);

        let tree_density = self
            .tree_noise
            .sample_point_2d((base_x as f64) * 0.5, (base_z as f64) * 0.5);
        let tree_count =
            decorate::tree_count_for(&mut decorate_rand, tree_density, surface_biome);
        decorate::generate_trees(
            world_map,
            chunk_x,
            chunk_z,
            &mut decorate_rand,
            surface_biome,
            tree_count,
        );
        decorate::generate_surface_plants(
            world_map,
            chunk_x,
            chunk_z,
            &mut decorate_rand,
            surface_biome,
        );

        for _ in 0..50 {
            let x = base_x + decorate_rand.next_int_bound(16) + 8;
            let bound = decorate_rand.next_int_bound(120) + 8;
            let y = decorate_rand.next_int_bound(bound);
            let z = base_z + decorate_rand.next_int_bound(16) + 8;
            springs::generate(world_map, BlockPos::new(x, y, z), Block::flowing_water)?;
        }

        for _ in 0..20 {
            let x = base_x + decorate_rand.next_int_bound(16) + 8;
            let inner = decorate_rand.next_int_bound(112) + 8;
            let middle = decorate_rand.next_int_bound(inner) + 8;
            let y = decorate_rand.next_int_bound(middle);
            let z = base_z + decorate_rand.next_int_bound(16) + 8;
            springs::generate(world_map, BlockPos::new(x, y, z), Block::flowing_lava)?;
        }

        let snow_climate = self.climate.sample(base_x + 8, base_z + 8);
        place_snow_layers(world_map, base_x, base_z, &snow_climate.temperature)?;

        Ok(())
    }

    fn dress_surface(&self, chunk: &mut Chunk, climate_sample: &Sample) {
        let mut rand = JavaRandom::new(
            (chunk.x as i64)
                .wrapping_mul(341873128712)
                .wrapping_add((chunk.z as i64).wrapping_mul(132897987541)),
        );

        let noise_scale = 1.0 / 32.0;
        let base_x: f64 = (chunk.x * 16) as f64;
        let base_z: f64 = (chunk.z * 16) as f64;

        let mut sand_field = [0.0f64; 256];
        self.surface_noise.generate(
            &mut sand_field,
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
                let surface_biome = climate_sample.biome_at(x, z);
                let noise_index = x * 16 + z;
                let sandy = sand_field[noise_index] + rand.next_double() * 0.2 > 0.0;
                let gravelly = gravel_field[noise_index] + rand.next_double() * 0.2 > 3.0;
                let surface_depth: i32 =
                    (depth_field[noise_index] / 3.0 + 3.0 + rand.next_double() * 0.25) as i32;

                let mut remaining_filler: i32 = -1;
                let mut top_block = block_of(surface_biome.top_block());
                let mut filler_block = block_of(surface_biome.filler_block());

                for y in (0..=127i32).rev() {
                    if y <= rand.next_int_bound(5) {
                        chunk.set_block(x as u32, y as u32, z as u32, Block::bedrock);
                        continue;
                    }

                    let current = chunk.get_block(x as u32, y as u32, z as u32);
                    if current == Block::air {
                        remaining_filler = -1;
                        continue;
                    }
                    if current != Block::stone {
                        continue;
                    }

                    if remaining_filler == -1 {
                        if surface_depth <= 0 {
                            top_block = Block::air;
                            filler_block = Block::stone;
                        } else if y >= SEA_LEVEL - 4 && y <= SEA_LEVEL + 1 {
                            top_block = block_of(surface_biome.top_block());
                            filler_block = block_of(surface_biome.filler_block());
                            if gravelly {
                                top_block = Block::air;
                                filler_block = Block::gravel;
                            }
                            if sandy {
                                top_block = Block::sand;
                                filler_block = Block::sand;
                            }
                        }

                        if y < SEA_LEVEL && top_block == Block::air {
                            top_block = Block::stationary_water;
                        }

                        remaining_filler = surface_depth;
                        let placed =
                            if y >= SEA_LEVEL - 1 { top_block } else { filler_block };
                        chunk.set_block(x as u32, y as u32, z as u32, placed);
                    } else if remaining_filler > 0 {
                        remaining_filler -= 1;
                        chunk.set_block(x as u32, y as u32, z as u32, filler_block);
                        if remaining_filler == 0 && filler_block == Block::sand {
                            remaining_filler = rand.next_int_bound(4);
                            filler_block = Block::sandstone;
                        }
                    }
                }
            }
        }
    }
}

impl ShapeGenerator for TerrainGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        TerrainGenerator::generate_shape(self, chunk);
    }
}

struct Picker<'a> {
    climate: &'a Sample,
}

impl density::Picker for Picker<'_> {
    fn pick(&self, bx: u32, by: u32, bz: u32, value: f64) -> Block {
        if value > 0.0 {
            return Block::stone;
        }
        if by >= SEA_LEVEL as u32 {
            return Block::air;
        }
        let temperature = self.climate.temperature[(bx as usize) * GRID_SIZE + bz as usize];
        if temperature < 0.5 && by >= (SEA_LEVEL - 1) as u32 {
            Block::ice
        } else {
            Block::stationary_water
        }
    }
}

fn block_of(id: rosebed_worldgen::shim::Block) -> Block {
    match id {
        rosebed_worldgen::shim::Block::Air => Block::air,
        rosebed_worldgen::shim::Block::Grass => Block::grass,
        rosebed_worldgen::shim::Block::Dirt => Block::dirt,
        rosebed_worldgen::shim::Block::Sand => Block::sand,
    }
}

fn find_top_solid_block(world_map: &World, x: i32, z: i32) -> i32 {
    let mut y: i32 = 127;
    while y > 0 {
        let material = world_map.get_block(BlockPos::new(x, y, z)).material();
        if material.is_solid() || material.is_liquid() {
            return y + 1;
        }
        y -= 1;
    }
    -1
}

fn place_snow_layers(
    world_map: &mut World,
    base_x: i32,
    base_z: i32,
    temperatures: &[f64; GRID_SIZE * GRID_SIZE],
) -> GenResult<()> {
    let origin_x = base_x + 8;
    let origin_z = base_z + 8;

    for x in origin_x..origin_x + 16 {
        for z in origin_z..origin_z + 16 {
            let top_y = find_top_solid_block(world_map, x, z);
            let climate_idx = ((x - origin_x) * GRID_SIZE as i32 + (z - origin_z)) as usize;
            let altitude_penalty = (top_y - 64) as f64 / 64.0 * 0.3;
            let temperature = temperatures[climate_idx] - altitude_penalty;
            if temperature >= 0.5 || top_y <= 0 || top_y >= 128 {
                continue;
            }

            if world_map.get_block(BlockPos::new(x, top_y, z)) != Block::air {
                continue;
            }
            let below = world_map
                .get_block(BlockPos::new(x, top_y - 1, z))
                .material();
            if !below.is_solid() || below == Material::Ice {
                continue;
            }

            world_map.set_block_with_notify(BlockPos::new(x, top_y, z), Block::snow_layer)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_worldgen::biome::Biome;

    fn grass_plateau_world() -> World {
        let mut w = World::new();
        for chunk_x in 0..=1 {
            for chunk_z in 0..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16 {
                    for z in 0..16 {
                        chunk.set_block(x as u32, 70, z as u32, Block::grass);
                    }
                }
            }
        }
        w
    }

    fn uniform_temperatures(value: f64) -> [f64; GRID_SIZE * GRID_SIZE] {
        [value; GRID_SIZE * GRID_SIZE]
    }

    #[test]
    fn snow_layers_form_on_solid_ground_in_cold_climates_but_not_warm_ones() {
        let mut cold_world = grass_plateau_world();
        let cold = uniform_temperatures(0.1);
        place_snow_layers(&mut cold_world, 0, 0, &cold).unwrap();

        let mut found_snow = false;
        for x in 8..24 {
            for z in 8..24 {
                if cold_world.get_block(BlockPos::new(x, 71, z)) == Block::snow_layer {
                    found_snow = true;
                }
            }
        }
        assert!(found_snow);

        let mut warm_world = grass_plateau_world();
        let warm = uniform_temperatures(0.9);
        place_snow_layers(&mut warm_world, 0, 0, &warm).unwrap();

        for x in 8..24 {
            for z in 8..24 {
                assert_ne!(
                    Block::snow_layer,
                    warm_world.get_block(BlockPos::new(x, 71, z))
                );
            }
        }
    }

    #[test]
    fn the_snow_pass_covers_the_16x16_area_starting_eight_blocks_into_the_chunk() {
        let mut w = grass_plateau_world();
        let cold = uniform_temperatures(0.1);
        place_snow_layers(&mut w, 0, 0, &cold).unwrap();

        for x in 8..24 {
            for z in 8..24 {
                assert_eq!(Block::snow_layer, w.get_block(BlockPos::new(x, 71, z)));
            }
        }
        assert_eq!(Block::air, w.get_block(BlockPos::new(7, 71, 8)));
        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 71, 7)));
        assert_eq!(Block::air, w.get_block(BlockPos::new(24, 71, 24)));
    }

    #[test]
    fn snow_does_not_settle_on_ice() {
        let mut w = grass_plateau_world();
        w.set_block(BlockPos::new(12, 70, 12), Block::ice);

        let cold = uniform_temperatures(0.1);
        place_snow_layers(&mut w, 0, 0, &cold).unwrap();

        assert_eq!(Block::air, w.get_block(BlockPos::new(12, 71, 12)));
        assert_eq!(Block::snow_layer, w.get_block(BlockPos::new(13, 71, 12)));
    }

    fn uniform_climate(temperature: f64, humidity: f64) -> Sample {
        Sample {
            temperature: [temperature; GRID_SIZE * GRID_SIZE],
            humidity: [humidity; GRID_SIZE * GRID_SIZE],
        }
    }

    #[test]
    fn surface_dressing_lays_sandstone_under_a_deserts_sand() {
        let generator = TerrainGenerator::new(4242);

        let mut chunk = Chunk::new(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..81 {
                    chunk.set_block(x as u32, y as u32, z as u32, Block::stone);
                }
            }
        }

        let desert = uniform_climate(0.99, 0.05);
        assert_eq!(Biome::Desert, desert.biome_at(0, 0));
        generator.dress_surface(&mut chunk, &desert);

        assert_eq!(Block::sand, chunk.get_block(8, 80, 8));

        let mut found_sandstone = false;
        for x in 0..16 {
            for z in 0..16 {
                let mut y: u32 = 79;
                while y > 5 {
                    if chunk.get_block(x as u32, y, z as u32) == Block::sandstone {
                        found_sandstone = true;
                    }
                    y -= 1;
                }
            }
        }
        assert!(found_sandstone);
    }

    #[test]
    fn surface_dressing_stops_the_stone_column_with_a_jagged_bedrock_floor() {
        let generator = TerrainGenerator::new(4242);

        let mut chunk = Chunk::new(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..81 {
                    chunk.set_block(x as u32, y as u32, z as u32, Block::stone);
                }
            }
        }

        let plains = uniform_climate(0.99, 0.4);
        generator.dress_surface(&mut chunk, &plains);

        let mut lowest_top: u32 = 127;
        let mut highest_top: u32 = 0;
        for x in 0..16 {
            for z in 0..16 {
                assert_eq!(Block::bedrock, chunk.get_block(x as u32, 0, z as u32));

                let mut top: u32 = 0;
                for y in 0..8 {
                    if chunk.get_block(x as u32, y, z as u32) == Block::bedrock {
                        top = y;
                    }
                }
                assert!(top <= 4);
                lowest_top = lowest_top.min(top);
                highest_top = highest_top.max(top);
            }
        }
        assert!(lowest_top < highest_top);
    }

    #[test]
    fn generated_chunk_has_bedrock_at_the_bottom_and_grass_somewhere() {
        let mut generator = TerrainGenerator::new(12345);

        let mut w = World::new();
        let chunk = w.get_or_generate_chunk(&mut generator, 0, 0);

        assert_eq!(Block::bedrock, chunk.get_block(8, 0, 8));

        let mut found_grass = false;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..128 {
                    if chunk.get_block(x as u32, y as u32, z as u32) == Block::grass {
                        found_grass = true;
                    }
                }
            }
        }
        assert!(found_grass);
    }

    #[test]
    fn different_seeds_produce_different_terrain() {
        let mut gen_a = TerrainGenerator::new(1);
        let mut gen_b = TerrainGenerator::new(2);

        let mut w_a = World::new();
        let mut w_b = World::new();
        let chunk_a = w_a.get_or_generate_chunk(&mut gen_a, 0, 0);
        let chunk_b = w_b.get_or_generate_chunk(&mut gen_b, 0, 0);

        let mut any_different = false;
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    if chunk_a.get_block(x as u32, y as u32, z as u32)
                        != chunk_b.get_block(x as u32, y as u32, z as u32)
                    {
                        any_different = true;
                    }
                }
            }
        }
        assert!(any_different);
    }

    #[test]
    fn the_same_seed_and_chunk_position_are_deterministic() {
        let mut generator = TerrainGenerator::new(777);

        let mut w_a = World::new();
        let mut w_b = World::new();
        let chunk_a = w_a.get_or_generate_chunk(&mut generator, 3, -2);
        let chunk_b = w_b.get_or_generate_chunk(&mut generator, 3, -2);

        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    assert_eq!(
                        chunk_a.get_block(x as u32, y as u32, z as u32),
                        chunk_b.get_block(x as u32, y as u32, z as u32),
                    );
                }
            }
        }
    }

    #[test]
    fn a_cold_ocean_freezes_over_at_sea_level() {
        let mut generator = TerrainGenerator::new(777);

        let mut w = World::new();
        let chunk = w.get_or_generate_chunk(&mut generator, -12, -12);

        for x in 0..16 {
            for z in 0..16 {
                assert!(chunk.get_temperature(x as u32, z as u32) < 0.5);
                assert_eq!(Block::ice, chunk.get_block(x as u32, 63, z as u32));
                assert_eq!(
                    Block::stationary_water,
                    chunk.get_block(x as u32, 62, z as u32)
                );
            }
        }
    }

    #[test]
    fn a_warm_ocean_keeps_water_at_sea_level() {
        let mut generator = TerrainGenerator::new(1);

        let mut w = World::new();
        let chunk = w.get_or_generate_chunk(&mut generator, 0, 0);

        for x in 0..16 {
            for z in 0..16 {
                assert_ne!(Block::ice, chunk.get_block(x as u32, 63, z as u32));
            }
        }
    }
}
