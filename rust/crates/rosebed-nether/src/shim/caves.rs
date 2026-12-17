//! Re-export of the real `rosebed-worldgen-features` carver
//! (`src/world/gen/caves.zig`).
//!
//! Its `Chunk` shim is now the real `rosebed-chunk` column, so `carve` takes
//! exactly the chunk type this crate uses and no adapter is needed.

pub use rosebed_worldgen_features::caves::{Variant, carve};
