//! PORT-STUB: `testing.flatWorld` from `src/world/testing.zig`.
//!
//! `rosebed-chunk-view::testing::flat_world` is the real port, but it builds
//! its own local shim world; this helper is the same two loops over the real
//! `rosebed-world` world and `rosebed-chunk` column the mesher uses.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::WIDTH;
use rosebed_world::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();

    let chunk = w.create_chunk(0, 0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x as u32, y, z as u32, Block::stone);
                y += 1;
            }
        }
    }
    w
}
