//! Port of the `light.zig` pieces this crate needs.
//!
//! `rosebed-light` is the full port, but it cannot be depended on from here:
//! it depends on `rosebed-terrain`, which depends on this crate. So the
//! nether keeps a local copy of the parts it uses: opacity and emission, the
//! column skylight used by `mushroomCanStayAt`, `generateSkylightMap`, and the
//! sky/block flood fill `relightChunk` runs after decoration.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::Block;
use crate::shim::chunk::{Chunk, HEIGHT, WIDTH};
use crate::shim::world::World;

pub const MAX_LEVEL: u8 = 15;

pub fn opacity(id: Block) -> u8 {
    match id {
        Block::flowing_water | Block::stationary_water | Block::ice => 3,
        Block::leaves | Block::web => 1,
        Block::flowing_lava | Block::stationary_lava => 255,
        Block::stairs_wood | Block::stairs_cobblestone | Block::slab | Block::farmland => 255,
        _ => {
            if id.is_opaque_cube() {
                255
            } else {
                0
            }
        }
    }
}

pub fn emission(id: Block) -> u8 {
    match id {
        Block::flowing_lava
        | Block::stationary_lava
        | Block::glowstone
        | Block::fire
        | Block::locked_chest => 15,
        Block::torch => 14,
        Block::portal => 11,
        Block::burning_furnace => 13,
        Block::ore_redstone_glowing | Block::repeater_on => 9,
        Block::torch_redstone_on => 7,
        _ => 0,
    }
}

pub fn column_sky_light(world: &World, pos: BlockPos) -> i32 {
    let mut value: i32 = 15;
    let mut above: i32 = 127;
    while above > pos.y {
        value -= opacity(world.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
        if value <= 0 {
            return 0;
        }
        above -= 1;
    }
    value
}

pub fn generate_height_map(chunk: &mut Chunk) {
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y: u32 = HEIGHT as u32 - 1;
            while y > 0 && opacity(chunk.get_block(x as u32, y - 1, z as u32)) == 0 {
                y -= 1;
            }
            chunk.set_height_value(x as u32, z as u32, y as u8);
        }
    }
}

pub fn generate_skylight_map(chunk: &mut Chunk) {
    generate_height_map(chunk);

    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut level: i32 = MAX_LEVEL as i32;
            let mut y: i32 = HEIGHT as i32 - 1;
            loop {
                level -= opacity(chunk.get_block(x as u32, y as u32, z as u32)) as i32;
                if level > 0 {
                    chunk.set_sky_light(x as u32, y as u32, z as u32, level as u8);
                }
                y -= 1;
                if y <= 0 || level <= 0 {
                    break;
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sky,
    Block,
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
}

fn get_light(world: &World, kind: Kind, pos: BlockPos) -> u8 {
    match kind {
        Kind::Sky => world.get_sky_light(pos),
        Kind::Block => world.get_block_light(pos),
    }
}

fn set_light(world: &mut World, kind: Kind, pos: BlockPos, value: u8) {
    match kind {
        Kind::Sky => world.set_sky_light(pos, value),
        Kind::Block => world.set_block_light(pos, value),
    }
}

fn inside(pos: BlockPos, min_x: i32, min_z: i32) -> bool {
    pos.y >= 0
        && pos.y < HEIGHT as i32
        && pos.x >= min_x
        && pos.x < min_x + WIDTH as i32
        && pos.z >= min_z
        && pos.z < min_z + WIDTH as i32
}

/// The flood fill behind `Propagation.run`: each queued cell spreads to its
/// six neighbours, losing the neighbour's spread cost.
fn propagate(world: &mut World, mut queue: Vec<BlockPos>, kind: Kind, min_x: i32, min_z: i32) {
    const OFFSETS: [(i32, i32, i32); 6] = [
        (-1, 0, 0),
        (1, 0, 0),
        (0, -1, 0),
        (0, 1, 0),
        (0, 0, -1),
        (0, 0, 1),
    ];

    let mut head: usize = 0;
    while head < queue.len() {
        let node = queue[head];
        head += 1;

        let level = get_light(world, kind, node);
        if level <= 1 {
            continue;
        }

        for (dx, dy, dz) in OFFSETS {
            let next = node.offset(dx, dy, dz);
            if !inside(next, min_x, min_z) {
                continue;
            }

            let cost = spread_cost(world.get_block(next));
            if level <= cost {
                continue;
            }

            let spread = level - cost;
            if spread <= get_light(world, kind, next) {
                continue;
            }

            set_light(world, kind, next, spread);
            queue.push(next);
        }
    }
}

fn sky_can_spread(chunk: &Chunk, lx: usize, ly: usize, lz: usize, sky_floor: u8) -> bool {
    if ly == sky_floor as usize {
        return true;
    }
    let last = WIDTH - 1;
    if lx > 0 && chunk.get_height_value(lx as u32 - 1, lz as u32) as usize > ly {
        return true;
    }
    if lx < last && chunk.get_height_value(lx as u32 + 1, lz as u32) as usize > ly {
        return true;
    }
    if lz > 0 && chunk.get_height_value(lx as u32, lz as u32 - 1) as usize > ly {
        return true;
    }
    if lz < last && chunk.get_height_value(lx as u32, lz as u32 + 1) as usize > ly {
        return true;
    }
    false
}

/// A border cell of a neighbour chunk, so its light can flow into this one.
struct Side {
    chunk_x: i32,
    chunk_z: i32,
    local_x: Option<u32>,
    local_z: Option<u32>,
}

fn seed_border(world: &World, queue: &mut Vec<BlockPos>, kind: Kind, chunk_x: i32, chunk_z: i32) {
    let last = WIDTH as i32 - 1;
    let sides = [
        Side {
            chunk_x: chunk_x - 1,
            chunk_z,
            local_x: Some(last as u32),
            local_z: None,
        },
        Side {
            chunk_x: chunk_x + 1,
            chunk_z,
            local_x: Some(0),
            local_z: None,
        },
        Side {
            chunk_x,
            chunk_z: chunk_z - 1,
            local_x: None,
            local_z: Some(last as u32),
        },
        Side {
            chunk_x,
            chunk_z: chunk_z + 1,
            local_x: None,
            local_z: Some(0),
        },
    ];

    for side in sides {
        let Some(neighbor) = world.get_chunk(side.chunk_x, side.chunk_z) else {
            continue;
        };
        let origin_x = side.chunk_x * WIDTH as i32;
        let origin_z = side.chunk_z * WIDTH as i32;

        for along in 0..WIDTH as u32 {
            let lx = side.local_x.unwrap_or(along);
            let lz = side.local_z.unwrap_or(along);
            for ly in 0..HEIGHT as u32 {
                let level = match kind {
                    Kind::Sky => neighbor.get_sky_light(lx, ly, lz),
                    Kind::Block => neighbor.get_block_light(lx, ly, lz),
                };
                if level > 1 {
                    queue.push(BlockPos::new(
                        origin_x + lx as i32,
                        ly as i32,
                        origin_z + lz as i32,
                    ));
                }
            }
        }
    }
}

/// `light.relightChunk`: recompute one chunk's height map and both light
/// layers, then flood-fill from the sky, from emitting blocks, and from the
/// already lit neighbouring chunks.
pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    if world.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }

    let min_x = chunk_x * WIDTH as i32;
    let min_z = chunk_z * WIDTH as i32;

    let mut sky_queue: Vec<BlockPos> = Vec::new();
    let mut lamp_queue: Vec<BlockPos> = Vec::new();

    {
        let chunk = world.get_chunk_mut(chunk_x, chunk_z).unwrap();
        generate_height_map(chunk);

        chunk.sky_light = Default::default();
        chunk.block_light = Default::default();

        for lx in 0..WIDTH {
            for lz in 0..WIDTH {
                let sky_floor = chunk.get_height_value(lx as u32, lz as u32);
                let x = min_x + lx as i32;
                let z = min_z + lz as i32;

                for ly in 0..HEIGHT {
                    let y = ly as i32;
                    if ly >= sky_floor as usize {
                        chunk.set_sky_light(lx as u32, ly as u32, lz as u32, MAX_LEVEL);
                        if sky_can_spread(chunk, lx, ly, lz, sky_floor) {
                            sky_queue.push(BlockPos::new(x, y, z));
                        }
                    }
                    let emitted = emission(chunk.get_block(lx as u32, ly as u32, lz as u32));
                    if emitted > 0 {
                        chunk.set_block_light(lx as u32, ly as u32, lz as u32, emitted);
                        lamp_queue.push(BlockPos::new(x, y, z));
                    }
                }
            }
        }
    }

    seed_border(world, &mut sky_queue, Kind::Sky, chunk_x, chunk_z);
    seed_border(world, &mut lamp_queue, Kind::Block, chunk_x, chunk_z);

    propagate(world, sky_queue, Kind::Sky, min_x, min_z);
    propagate(world, lamp_queue, Kind::Block, min_x, min_z);
}
