//! Re-export of the real `rosebed-worldgen` climate sample
//! (`src/world/gen/Climate.zig`).
//!
//! `NetherGenerator.sampleClimate` only fills the two fixed grids; the noise
//! machinery behind `Climate` lives in `rosebed-worldgen` and is not needed
//! here, but the `Sample` container is the real one.

pub use rosebed_worldgen::climate::{GRID_SIZE, Sample};
