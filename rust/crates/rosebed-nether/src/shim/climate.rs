//! PORT-STUB: minimal `Climate.Sample` shim, extracted from
//! `src/world/gen/Climate.zig`.
//!
//! `NetherGenerator.sampleClimate` only fills the two fixed grids; the noise
//! machinery behind `Climate` itself is not ported here.

pub const GRID_SIZE: usize = 16;

pub struct Sample {
    pub temperature: [f64; GRID_SIZE * GRID_SIZE],
    pub humidity: [f64; GRID_SIZE * GRID_SIZE],
}
