//! PORT-STUB: minimal stand-in for `src/world/light.zig`.
//!
//! Keeps the brightness table and the stored-level lookup the monster AI
//! reads, plus a simplified relight used by the carried-over tests.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::Block;
use crate::shims::chunk::{HEIGHT, WIDTH};
use crate::shims::world::World;

pub const MAX_LEVEL: u8 = 15;

pub fn opacity(id: Block) -> u8 {
    match id {
        Block::StationaryWater => 3,
        Block::Web => 1,
        Block::StationaryLava => 255,
        Block::Farmland => 255,
        _ => {
            if id.is_opaque_cube() {
                255
            } else {
                0
            }
        }
    }
}

pub fn brightness_table(ambient: f32) -> [f32; 16] {
    let mut table = [0.0f32; 16];
    for (level, entry) in table.iter_mut().enumerate() {
        let darkness = 1.0 - level as f32 / 15.0;
        *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
    }
    table
}

fn stored_level_at(world: &World, pos: BlockPos) -> u8 {
    let sky = world
        .get_sky_light(pos)
        .saturating_sub(world.skylight_subtracted);
    sky.max(world.get_block_light(pos))
}

pub fn level_at(world: &World, pos: BlockPos) -> u8 {
    stored_level_at(world, pos)
}

pub fn brightness_at(world: &World, pos: BlockPos, minimum: u8) -> f32 {
    world.brightness[level_at(world, pos).max(minimum) as usize]
}

/// PORT-STUB: `light.relightChunk` reduced to a height-map refresh, a column
/// skylight fill and block-light emission. Neighbor propagation is not
/// shimmed; the carried-over tests set the light they need by hand.
pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    let Some(chunk) = world.get_chunk_mut(chunk_x, chunk_z) else {
        return;
    };

    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y = HEIGHT - 1;
            while y > 0 && opacity(chunk.get_block(x, y - 1, z)) == 0 {
                y -= 1;
            }
            chunk.set_height_value(x, z, y as u8);

            let mut level: i32 = MAX_LEVEL as i32;
            let mut sky_y = HEIGHT as i32 - 1;
            loop {
                level -= opacity(chunk.get_block(x, sky_y as usize, z)) as i32;
                if level > 0 {
                    chunk.set_sky_light(x, sky_y as usize, z, level as u8);
                }
                sky_y -= 1;
                if sky_y <= 0 || level <= 0 {
                    break;
                }
            }

            for y in 0..HEIGHT {
                chunk.set_block_light(x, y, z, 0);
            }
        }
    }
}
