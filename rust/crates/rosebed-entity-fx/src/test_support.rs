//! Shared test setup: the ported `world.testing.flatWorld` helper.

use rosebed_block::block::Block;
use rosebed_chunk::chunk;
use rosebed_world::world::World;

/// `testing.flatWorld`: one chunk of stone filling `y < floor_height`.
pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();
    {
        let chunk = w.create_chunk(0, 0);
        for x in 0..chunk::WIDTH as u32 {
            for z in 0..chunk::WIDTH as u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
    }
    w
}
