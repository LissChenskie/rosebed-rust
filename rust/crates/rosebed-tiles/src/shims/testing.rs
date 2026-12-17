//! PORT-STUB: stands in for `src/world/testing.zig`.
//!
//! Only `flatWorld` is extracted: a world with chunk (0, 0) created and a
//! stone floor up to `floor_height`. The allocator parameter is dropped
//! because Rust's containers own their allocations. It builds on the local
//! [`world`](super::world) adapter because `rosebed-world` cannot be a
//! dependency of this crate (see that module's cycle note).

use super::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    world.create_chunk(0, 0);
    world.floor_height = floor_height;
    world
}
