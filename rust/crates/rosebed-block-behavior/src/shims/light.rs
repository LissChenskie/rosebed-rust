//! PORT-STUB: minimal local stand-in for `src/world/light.zig`.
//!
//! `opacity`, `emission`, `levelAt` and `relightChunk` are extracted from the
//! original. The light propagation is the full algorithm; only the pieces
//! that need block variants outside the local subset (slabs and stairs
//! borrowing light) are reduced.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::Block;
use crate::shims::chunk::{Chunk, HEIGHT, WIDTH};
use crate::shims::world::World;

pub const MAX_LEVEL: u8 = 15;

pub fn opacity(id: Block) -> u8 {
    match id {
        // `.flowing_water, .stationary_water, .ice => 3`
        Block::StationaryWater | Block::Ice => 3,
        // `.leaves, .web => 1`
        Block::Leaves => 1,
        // `.stairs_wood, .stairs_cobblestone, .slab, .farmland => 255`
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

pub fn emission(id: Block) -> u8 {
    match id {
        // `.flowing_lava, .stationary_lava, .glowstone, .fire, .locked_chest => 15`
        Block::LockedChest => 15,
        _ => 0,
    }
}

fn stored_level_at(world: &World, pos: BlockPos) -> u8 {
    let sky = world.get_sky_light(pos).saturating_sub(world.skylight_subtracted);
    sky.max(world.get_block_light(pos))
}

pub fn level_at(world: &World, pos: BlockPos) -> u8 {
    // PORT-STUB: the real implementation lets slabs and stairs borrow light
    // from their neighbors; the local block subset has neither, so the stored
    // level is the whole answer.
    stored_level_at(world, pos)
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
}

pub fn generate_height_map(chunk: &mut Chunk) {
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            let mut y: u32 = HEIGHT as u32 - 1;
            while y > 0 && opacity(chunk.get_block(x, y - 1, z)) == 0 {
                y -= 1;
            }
            chunk.set_height_value(x, z, y as u8);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sky,
    Block,
}

struct Propagation {
    queue: Vec<BlockPos>,
    kind: Kind,
    min_x: i32,
    min_z: i32,
}

impl Propagation {
    fn get(&self, world: &World, pos: BlockPos) -> u8 {
        match self.kind {
            Kind::Sky => world.get_sky_light(pos),
            Kind::Block => world.get_block_light(pos),
        }
    }

    fn set(&self, world: &mut World, pos: BlockPos, value: u8) {
        match self.kind {
            Kind::Sky => world.set_sky_light(pos, value),
            Kind::Block => world.set_block_light(pos, value),
        }
    }

    fn inside(&self, pos: BlockPos) -> bool {
        pos.y >= 0
            && pos.y < HEIGHT
            && pos.x >= self.min_x
            && pos.x < self.min_x + WIDTH
            && pos.z >= self.min_z
            && pos.z < self.min_z + WIDTH
    }

    fn seed(&mut self, pos: BlockPos) {
        self.queue.push(pos);
    }

    fn run(&mut self, world: &mut World) {
        const OFFSETS: [[i32; 3]; 6] = [
            [-1, 0, 0],
            [1, 0, 0],
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
        ];

        let mut head: usize = 0;
        while head < self.queue.len() {
            let node = self.queue[head];
            head += 1;
            let level = self.get(world, node);
            if level <= 1 {
                continue;
            }

            for offset in OFFSETS {
                let next = node.offset(offset[0], offset[1], offset[2]);
                if !self.inside(next) {
                    continue;
                }

                let cost = spread_cost(world.get_block(next));
                if level <= cost {
                    continue;
                }

                let spread = level - cost;
                if spread <= self.get(world, next) {
                    continue;
                }

                self.set(world, next, spread);
                self.seed(next);
            }
        }
    }
}

fn sky_can_spread(chunk: &Chunk, lx: usize, ly: usize, lz: usize, sky_floor: u8) -> bool {
    if ly == sky_floor as usize {
        return true;
    }
    let last = WIDTH as usize - 1;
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

pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    let min_x = chunk_x * WIDTH;
    let min_z = chunk_z * WIDTH;

    let mut sky = Propagation {
        queue: Vec::new(),
        kind: Kind::Sky,
        min_x,
        min_z,
    };
    let mut lamps = Propagation {
        queue: Vec::new(),
        kind: Kind::Block,
        min_x,
        min_z,
    };

    {
        let Some(chunk) = world.get_chunk_mut(chunk_x, chunk_z) else {
            return;
        };
        generate_height_map(chunk);
        chunk.sky_light.fill(0);
        chunk.block_light.fill(0);

        for lx in 0..WIDTH as u32 {
            for lz in 0..WIDTH as u32 {
                let sky_floor = chunk.get_height_value(lx, lz);
                let x = min_x + lx as i32;
                let z = min_z + lz as i32;

                for ly in 0..HEIGHT as u32 {
                    let y = ly as i32;
                    if ly >= sky_floor as u32 {
                        chunk.set_sky_light(lx, ly, lz, MAX_LEVEL);
                        if sky_can_spread(chunk, lx as usize, ly as usize, lz as usize, sky_floor) {
                            sky.seed(BlockPos::new(x, y, z));
                        }
                    }
                    let emitted = emission(chunk.get_block(lx, ly, lz));
                    if emitted > 0 {
                        chunk.set_block_light(lx, ly, lz, emitted);
                        lamps.seed(BlockPos::new(x, y, z));
                    }
                }
            }
        }
    }

    seed_border(&mut sky, world, chunk_x, chunk_z);
    seed_border(&mut lamps, world, chunk_x, chunk_z);

    sky.run(world);
    lamps.run(world);
}

struct BorderSide {
    chunk_x: i32,
    chunk_z: i32,
    local_x: Option<u32>,
    local_z: Option<u32>,
}

fn seed_border(propagation: &mut Propagation, world: &World, chunk_x: i32, chunk_z: i32) {
    let last = WIDTH as u32 - 1;
    let sides = [
        BorderSide {
            chunk_x: chunk_x - 1,
            chunk_z,
            local_x: Some(last),
            local_z: None,
        },
        BorderSide {
            chunk_x: chunk_x + 1,
            chunk_z,
            local_x: Some(0),
            local_z: None,
        },
        BorderSide {
            chunk_x,
            chunk_z: chunk_z - 1,
            local_x: None,
            local_z: Some(last),
        },
        BorderSide {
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
        let origin_x = side.chunk_x * WIDTH;
        let origin_z = side.chunk_z * WIDTH;

        for along in 0..WIDTH as u32 {
            let lx = side.local_x.unwrap_or(along);
            let lz = side.local_z.unwrap_or(along);
            for ly in 0..HEIGHT as u32 {
                let level = match propagation.kind {
                    Kind::Sky => neighbor.get_sky_light(lx, ly, lz),
                    Kind::Block => neighbor.get_block_light(lx, ly, lz),
                };
                if level > 1 {
                    propagation.seed(BlockPos::new(
                        origin_x + lx as i32,
                        ly as i32,
                        origin_z + lz as i32,
                    ));
                }
            }
        }
    }
}
