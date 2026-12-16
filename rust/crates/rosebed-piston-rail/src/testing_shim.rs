// PORT-STUB: Minimal extraction of `src/world/testing.zig` covering exactly the
// flat test world `piston.zig` and `rail.zig` build their tests on. The full
// port lives elsewhere.

use crate::block_shim::Block;
use crate::world_shim::World;

/// From `testing.flatWorld`: one chunk of stone up to `floor_height`.
pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    let chunk = world.create_chunk(0, 0);
    for x in 0..16usize {
        for z in 0..16usize {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x, y as usize, z, Block::Stone);
                y += 1;
            }
        }
    }
    world
}
