//! Port of `src/world/gen/generator.zig`.

use rosebed_nether::nether_generator::{NetherGenerator, TEMPERATURE};
use rosebed_worldgen::climate::Sample;

use crate::shim::bridge;
use crate::shim::chunk::Chunk;
use crate::shim::world::{ShapeGenerator, World};
use crate::shim::GenResult;
use crate::terrain_generator::TerrainGenerator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Overworld,
    Nether,
}

impl Dimension {
    pub fn coordinate_scale(self) -> f64 {
        match self {
            Dimension::Overworld => 1.0,
            Dimension::Nether => 8.0,
        }
    }

    pub fn has_sky(self) -> bool {
        self == Dimension::Overworld
    }

    pub fn ambient_light(self) -> f32 {
        match self {
            Dimension::Overworld => 0.05,
            Dimension::Nether => 0.1,
        }
    }

    pub fn fog_color(self) -> [f32; 3] {
        match self {
            Dimension::Overworld => [0.7529412, 0.84705883, 1.0],
            Dimension::Nether => [0.2, 0.03, 0.03],
        }
    }

    pub fn other(self) -> Dimension {
        match self {
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
        }
    }

    pub fn region_path(self) -> &'static str {
        match self {
            Dimension::Overworld => "region",
            Dimension::Nether => "DIM-1/region",
        }
    }
}

pub enum Generator {
    Overworld(TerrainGenerator),
    Nether(NetherGenerator),
}

impl Generator {
    pub fn new(which: Dimension, seed: i64) -> Generator {
        match which {
            Dimension::Overworld => Generator::Overworld(TerrainGenerator::new(seed)),
            Dimension::Nether => Generator::Nether(NetherGenerator::new(seed)),
        }
    }

    pub fn dimension(&self) -> Dimension {
        match self {
            Generator::Overworld(_) => Dimension::Overworld,
            Generator::Nether(_) => Dimension::Nether,
        }
    }

    pub fn world_seed(&self) -> i64 {
        match self {
            Generator::Overworld(generator) => generator.world_seed,
            Generator::Nether(generator) => generator.world_seed,
        }
    }

    pub fn generate_shape(&mut self, chunk: &mut Chunk) {
        match self {
            Generator::Overworld(generator) => generator.generate_shape(chunk),
            Generator::Nether(generator) => {
                let mut target = bridge::nether_chunk_from(chunk);
                generator.generate_shape(&mut target);
                bridge::copy_back_from_nether_chunk(chunk, &target);
            }
        }
    }

    pub fn decorate_chunk(
        &mut self,
        world_map: &mut World,
        chunk_x: i32,
        chunk_z: i32,
    ) -> GenResult<()> {
        match self {
            Generator::Overworld(generator) => generator.decorate_chunk(world_map, chunk_x, chunk_z),
            Generator::Nether(generator) => {
                let mut mirror = bridge::nether_world_from(world_map);
                generator.decorate_chunk(&mut mirror, chunk_x, chunk_z);
                bridge::copy_back_from_nether_world(world_map, &mirror);
                Ok(())
            }
        }
    }

    pub fn sample_climate(&self, x: i32, z: i32) -> Sample {
        match self {
            Generator::Overworld(generator) => generator.sample_climate(x, z),
            Generator::Nether(generator) => {
                bridge::from_nether_sample(generator.sample_climate(x, z))
            }
        }
    }

    pub fn temperature_at(&self, x: i32, z: i32) -> f64 {
        match self {
            Generator::Overworld(generator) => generator.climate.temperature_at(x, z),
            Generator::Nether(_) => TEMPERATURE,
        }
    }
}

impl ShapeGenerator for Generator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        Generator::generate_shape(self, chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block;

    #[test]
    fn either_generator_answers_the_same_calls_and_reports_its_own_dimension() {
        let mut overworld = Generator::new(Dimension::Overworld, 12345);
        let mut nether = Generator::new(Dimension::Nether, 12345);

        assert_eq!(Dimension::Overworld, overworld.dimension());
        assert_eq!(Dimension::Nether, nether.dimension());
        assert_eq!(12345i64, overworld.world_seed());
        assert_eq!(12345i64, nether.world_seed());

        let mut overworld_chunk = Chunk::new(0, 0);
        overworld.generate_shape(&mut overworld_chunk);
        let mut nether_chunk = Chunk::new(0, 0);
        nether.generate_shape(&mut nether_chunk);

        assert_eq!(Block::bedrock, nether_chunk.get_block(8, 127, 8));
        assert_ne!(Block::bedrock, overworld_chunk.get_block(8, 127, 8));
        assert_eq!(1.0f64, nether.temperature_at(0, 0));
    }
}
