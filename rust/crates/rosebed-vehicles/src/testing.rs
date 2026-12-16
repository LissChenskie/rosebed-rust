//! Test support: `flatWorld` from `src/world/testing.zig`.
//!
//! `rosebed-world` does not expose a testing module yet, so the helper is
//! rebuilt here on the real `World` and `Chunk`.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::WIDTH;
use rosebed_world::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();
    let chunk = w.create_chunk(0, 0);
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            let mut y = 0u32;
            while y < floor_height {
                chunk.set_block(x, y, z, Block::stone);
                y += 1;
            }
        }
    }
    w
}
