//! Re-export of the real `rosebed-chunk` storage (`src/world/Chunk.zig` and
//! `src/world/NibbleArray.zig`).
//!
//! Both modules are fully ported upstream, so this is no longer a shim. The
//! only difference from the old local copy is the constructor name:
//! `Chunk::init` instead of `Chunk::new`.

pub use rosebed_chunk::chunk::{Chunk, HEIGHT, VOLUME, WIDTH};
pub use rosebed_chunk::nibble_array::NibbleArray;
