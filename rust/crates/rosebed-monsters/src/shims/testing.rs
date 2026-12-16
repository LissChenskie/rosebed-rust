//! PORT-STUB: minimal stand-in for `src/world/testing.zig`.

use crate::shims::block::Block;
use crate::shims::chunk::WIDTH;
use crate::shims::world::World;

pub fn flat_world(floor_height: u32) -> World {
    let mut world = World::new();
    let chunk = world.create_chunk(0, 0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            for y in 0..floor_height as usize {
                chunk.set_block(x, y, z, Block::Stone);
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
                    chunk.set_block(x, 0, z, Block::Stone);
                    if let Some(level) = sky_light {
                        chunk.set_sky_light(x, 1, z, level);
                    }
                }
            }
        }
    }
    world
}
