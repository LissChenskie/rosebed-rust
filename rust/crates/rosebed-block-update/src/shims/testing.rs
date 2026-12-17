//! PORT-STUB: stands in for `src/world/testing.zig`.
//!
//! Only `flatWorld` is extracted, the helper the ported `block_update.zig`
//! tests build their worlds with. The real helper lives in
//! `rosebed-chunk-view::testing`, but it builds `rosebed_world::world::World`,
//! while the ported tests drive this crate's `World` container, so this one is
//! kept. The Zig signature takes an allocator; Rust's collections own their
//! allocations, so it is dropped.

use rosebed_block::block::Block;
use rosebed_chunk::chunk;

use crate::shims::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::init();

    let chunk = world.create_chunk(0, 0);
    for x in 0..chunk::WIDTH as u32 {
        for z in 0..chunk::WIDTH as u32 {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x, y, z, Block::stone);
                y += 1;
            }
        }
    }
    world
}
