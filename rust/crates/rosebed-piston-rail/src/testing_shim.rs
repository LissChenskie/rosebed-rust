// PORT-STUB: Local extraction of `src/world/testing.zig`: the flat test world
// `piston.zig` and `rail.zig` build their tests on. The ports elsewhere build
// different `World` types (`rosebed-chunk-view::testing` returns
// `rosebed-world`'s `World`; `rosebed-tiles::shims::testing` keeps its own
// shim `World`), so this crate keeps its own builder for its `World`.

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
                chunk.set_block(x as u32, y, z as u32, Block::stone);
                y += 1;
            }
        }
    }
    world
}
