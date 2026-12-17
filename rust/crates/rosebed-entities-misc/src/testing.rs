//! Test world helpers, ported from `src/world/testing.zig`.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::WIDTH;
use rosebed_world::world::World;

/// `flatWorld`: one chunk of `floor_height` stone layers, everything else air.
pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();
    let chunk = w.create_chunk(0, 0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y = 0u32;
            while y < floor_height {
                chunk.set_block(x as u32, y, z as u32, Block::stone);
                y += 1;
            }
        }
    }
    w
}
