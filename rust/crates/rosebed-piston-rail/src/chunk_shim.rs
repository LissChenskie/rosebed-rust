//! Adapter over the `rosebed-chunk` port of `src/world/Chunk.zig`.
//!
//! `Chunk` is the real port (blocks, metadata nibbles, lighting, height map,
//! climate and save bookkeeping). The `i32` dimension aliases are kept because
//! the world shim's coordinate helpers (`floorDiv`/`floorMod`) work in `i32`.

pub use rosebed_chunk::chunk::Chunk;

/// From `Chunk.width`.
pub const WIDTH: i32 = rosebed_chunk::chunk::WIDTH as i32;
/// From `Chunk.height`.
pub const HEIGHT: i32 = rosebed_chunk::chunk::HEIGHT as i32;
/// From `Chunk.volume`.
pub const VOLUME: usize = rosebed_chunk::chunk::VOLUME;
