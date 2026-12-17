//! PORT-STUB: stands in for `src/world/testing.zig`.
//!
//! Only `flatWorld` is extracted: a world with chunk (0, 0) created and a
//! stone floor up to `floor_height`, written block by block like the Zig
//! helper does. The allocator parameter is dropped because Rust's containers
//! own their allocations. It builds on the local [`world`](super::world)
//! adapter because `rosebed-world` cannot be a dependency of this crate (see
//! that module's cycle note).

use rosebed_core::world::block_pos::BlockPos;

use super::block::Block;
use super::world::{chunk_width, World};

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    world.create_chunk(0, 0);
    for x in 0..chunk_width {
        for z in 0..chunk_width {
            let mut y: u32 = 0;
            while y < floor_height {
                world.set_block(BlockPos::new(x, y as i32, z), Block::stone);
                y += 1;
            }
        }
    }
    world
}
