//! PORT-STUB: stands in for `src/world/testing.zig`.
//!
//! Only `flatWorld` is extracted: a world with chunk (0, 0) created and a
//! stone floor up to `floor_height`. The allocator parameter is dropped
//! because Rust's containers own their allocations.

use super::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    world.create_chunk(0, 0);
    world.floor_height = floor_height;
    world
}
