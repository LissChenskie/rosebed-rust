//! PORT-STUB (kept): bridge for `src/world/gen/TerrainGenerator.zig` (and
//! `src/world/gen/Climate.zig` for the sample it returns).
//!
//! `World.zig` only ever calls `generateShape`, `decorateChunk` and
//! `sampleClimate` on its generator. `sample_climate` returns the real
//! `rosebed_worldgen::climate::Sample`. The shape/decorate entry points stay
//! behind this trait because `rosebed-terrain` cannot depend on this crate
//! (`rosebed-world` -> `rosebed-light` -> `rosebed-terrain`): its
//! `decorate_chunk` takes that crate's own `shim::world::World`, and its shape
//! pass takes the compat `shim::chunk::Chunk` wrapper around the real chunk.
//! The test generator also needs to inject a deterministic flat shape without
//! dragging the whole terrain stack into every world test. Replace the trait
//! with `rosebed_terrain::generator::Generator` once that crate is written
//! against `rosebed-chunk`/`rosebed-world` types directly.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::{Chunk, WIDTH};
use rosebed_worldgen::climate::{Sample, GRID_SIZE};
use crate::world::World;

/// The `anytype` generator parameter of `World.getOrGenerateChunk`,
/// `stepDecorate` and `ensureDecorated`, spelled as a trait.
pub trait Generator {
    fn generate_shape(&mut self, chunk: &mut Chunk);
    fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32);
    fn sample_climate(&mut self, x: i32, z: i32) -> Sample;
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

    fn sample_climate(&mut self, _x: i32, _z: i32) -> Sample {
        Sample {
            temperature: [0.5; GRID_SIZE * GRID_SIZE],
            humidity: [0.5; GRID_SIZE * GRID_SIZE],
        }
    }
}
