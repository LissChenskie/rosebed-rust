//! `src/world/light.zig` for the mesher.
//!
//! The light rules are the real `rosebed-light` port: [`level_at`],
//! [`brightness_at`] and [`emission`] are the engine's own functions, generic
//! over its `LightWorld` trait. [`ChunkView`](super::ChunkView) implements that
//! trait read-only and `rosebed-world` implements it for the real `World`, so
//! the mesher and its tests both sample through the same code.
//!
//! Relighting a chunk goes through `rosebed-world`'s `light_bridge` onto the
//! real engine.

pub use rosebed_light::light::{brightness_at, emission, level_at};

use rosebed_world::world::World;

/// `relightChunk`, run by the real `rosebed-light` engine through the
/// `rosebed-world` bridge (which only moves the 3x3 chunk neighbourhood in and
/// out of the engine's own world container).
pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
    rosebed_world::light_bridge::relight_chunk(world_map, chunk_x, chunk_z);
}
