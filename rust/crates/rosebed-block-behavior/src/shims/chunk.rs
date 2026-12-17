//! Re-export of the real `rosebed-chunk` column.
//!
//! `rosebed-chunk` is the workspace port of `src/world/Chunk.zig`: the same
//! block array layout (index `(x << 11) | (z << 7) | y`), packed nibble arrays
//! for metadata and light, the height map and the per-column climate. It is
//! used directly instead of keeping a second copy of the storage layout here.

pub use rosebed_chunk::chunk::{Chunk, HEIGHT, VOLUME, WIDTH};
