//! PORT-STUB: minimal stand-in for `src/world/testing.zig`.
//!
//! Built on the real `rosebed-world`/`rosebed-chunk`/`rosebed-block` types;
//! only the two small world fixtures the monster tests use are kept.
//! `rosebed-chunk-view::testing` ports `testing.zig` fully, but its fixtures
//! build that crate's own `chunk_view` world shim, not
//! `rosebed-world::World`, so they cannot be reused here.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::WIDTH;
use rosebed_world::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    let chunk = world.create_chunk(0, 0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            for y in 0..floor_height as usize {
                chunk.set_block(x as u32, y as u32, z as u32, Block::stone);
            }
        }
    }
    world
}

pub fn stone_floor(sky_light: Option<u8>) -> World {
    let mut world = World::new();
    for chunk_x in -2..=2 {
        for chunk_z in -2..=2 {
            let chunk = world.create_chunk(chunk_x, chunk_z);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                    if let Some(level) = sky_light {
                        chunk.set_sky_light(x as u32, 1, z as u32, level);
                    }
                }
            }
        }
    }
    world
}
