//! PORT-STUB: stands in for `src/world/gen/TerrainGenerator.zig` (and
//! `src/world/gen/Climate.zig` for the sample it returns).
//!
//! `World.zig` only ever calls `generateShape`, `decorateChunk` and
//! `sampleClimate` on its generator. The real generator pulls in caves,
//! decorators, lakes, dungeons and the whole noise stack, so this shim
//! declares the interface and provides a deterministic flat generator for the
//! World tests. Replace it with the real crate once the world generator is
//! ported.

use crate::block_shim::Block;
use crate::chunk_shim::{Chunk, WIDTH};
use crate::world::World;

pub const CLIMATE_GRID: usize = 16;

/// `Climate.Sample`: a 16x16 grid of temperature/humidity values.
pub struct ClimateSample {
    pub temperature: [f64; CLIMATE_GRID * CLIMATE_GRID],
    pub humidity: [f64; CLIMATE_GRID * CLIMATE_GRID],
}

impl ClimateSample {
    pub fn uniform(temperature: f64, humidity: f64) -> ClimateSample {
        ClimateSample {
            temperature: [temperature; CLIMATE_GRID * CLIMATE_GRID],
            humidity: [humidity; CLIMATE_GRID * CLIMATE_GRID],
        }
    }
}

/// The `anytype` generator parameter of `World.getOrGenerateChunk`,
/// `stepDecorate` and `ensureDecorated`, spelled as a trait.
pub trait Generator {
    fn generate_shape(&mut self, chunk: &mut Chunk);
    fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32);
    fn sample_climate(&mut self, x: i32, z: i32) -> ClimateSample;
}

/// Deterministic stand-in for `TerrainGenerator`: bedrock at y=0, stone up to
/// `floor`, air above, no decoration and a temperate climate.
#[derive(Clone, Copy, Debug)]
pub struct FlatGenerator {
    pub floor: usize,
}

impl FlatGenerator {
    pub fn new(floor: usize) -> FlatGenerator {
        FlatGenerator { floor }
    }
}

impl Default for FlatGenerator {
    fn default() -> Self {
        FlatGenerator::new(64)
    }
}

impl Generator for FlatGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                chunk.set_block(x as u32, 0, z as u32, Block::bedrock);
                for y in 1..self.floor {
                    chunk.set_block(x as u32, y as u32, z as u32, Block::stone);
                }
            }
        }
    }

    fn decorate_chunk(&mut self, _world: &mut World, _chunk_x: i32, _chunk_z: i32) {}

    fn sample_climate(&mut self, _x: i32, _z: i32) -> ClimateSample {
        ClimateSample::uniform(0.5, 0.5)
    }
}
