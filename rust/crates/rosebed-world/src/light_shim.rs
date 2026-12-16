//! PORT-STUB: stands in for `src/world/light.zig`.
//!
//! `World.zig` uses three entry points: the precomputed `brightness_table`,
//! `generateSkylightMap` (after shape generation) and `relightChunk` (after
//! decorating). All three are ported faithfully here - they only need the
//! small `Chunk` shim and the World light accessors - so the light-dependent
//! World tests keep their real meaning. The remaining light helpers
//! (`levelAt`, `brightnessAt`, ...) are included because they are cheap and
//! keep the port coherent.

use crate::block_shim::Block;
use crate::chunk_shim::{Chunk, HEIGHT, WIDTH};
use crate::world::World;
use rosebed_core::world::block_pos::BlockPos;

pub const MAX_LEVEL: u8 = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sky,
    Block,
}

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

pub fn brightness_table(ambient: f32) -> [f32; 16] {
    let mut table = [0.0f32; 16];
    for (level, entry) in table.iter_mut().enumerate() {
        let darkness = 1.0 - level as f32 / 15.0;
        *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
    }
    table
}

pub fn default_brightness_table() -> [f32; 16] {
    brightness_table(0.05)
}

fn stored_level_at(world: &World, pos: BlockPos) -> u8 {
    let sky = world
        .get_sky_light(pos)
        .saturating_sub(world.skylight_subtracted);
    sky.max(world.get_block_light(pos))
}

fn borrows_neighbor_light(id: Block) -> bool {
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world: &World, pos: BlockPos) -> u8 {
    if !borrows_neighbor_light(world.get_block(pos)) {
        return stored_level_at(world, pos);
    }
    let mut level = stored_level_at(world, pos.offset(0, 1, 0));
    level = level.max(stored_level_at(world, pos.offset(1, 0, 0)));
    level = level.max(stored_level_at(world, pos.offset(-1, 0, 0)));
    level = level.max(stored_level_at(world, pos.offset(0, 0, 1)));
    level = level.max(stored_level_at(world, pos.offset(0, 0, -1)));
    level
}

pub fn brightness_at(world: &World, pos: BlockPos, minimum: u8) -> f32 {
    world.brightness[level_at(world, pos).max(minimum) as usize]
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
}

pub fn generate_height_map(chunk: &mut Chunk) {
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y = HEIGHT - 1;
            while y > 0 && opacity(chunk.get_block(x as u32, (y - 1) as u32, z as u32)) == 0 {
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

struct Propagation {
    kind: Kind,
    min_x: i32,
    min_z: i32,
    queue: Vec<BlockPos>,
}

impl Propagation {
    fn new(kind: Kind, min_x: i32, min_z: i32) -> Propagation {
        Propagation {
            kind,
            min_x,
            min_z,
            queue: Vec::new(),
        }
    }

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
            && pos.y < HEIGHT as i32
            && pos.x >= self.min_x
            && pos.x < self.min_x + WIDTH as i32
            && pos.z >= self.min_z
            && pos.z < self.min_z + WIDTH as i32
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

        let mut head = 0;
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
    if ly as u8 == sky_floor {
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

struct BorderSide {
    chunk_x: i32,
    chunk_z: i32,
    local_x: Option<u32>,
    local_z: Option<u32>,
}

fn seed_border(propagation: &mut Propagation, world: &World, chunk_x: i32, chunk_z: i32) {
    let last = (WIDTH - 1) as u32;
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
        let origin_x = side.chunk_x * WIDTH as i32;
        let origin_z = side.chunk_z * WIDTH as i32;

        for along in 0..WIDTH {
            let lx = side.local_x.unwrap_or(along as u32);
            let lz = side.local_z.unwrap_or(along as u32);
            for ly in 0..HEIGHT {
                let level = match propagation.kind {
                    Kind::Sky => neighbor.get_sky_light(lx, ly as u32, lz),
                    Kind::Block => neighbor.get_block_light(lx, ly as u32, lz),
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

pub fn relight_chunk(world: &mut World, chunk_x: i32, chunk_z: i32) {
    if world.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }
    {
        let chunk = world.get_chunk_mut(chunk_x, chunk_z).unwrap();
        generate_height_map(chunk);
        chunk.sky_light = Default::default();
        chunk.block_light = Default::default();
    }

    let min_x = chunk_x * WIDTH as i32;
    let min_z = chunk_z * WIDTH as i32;

    let mut sky = Propagation::new(Kind::Sky, min_x, min_z);
    let mut lamps = Propagation::new(Kind::Block, min_x, min_z);

    for lx in 0..WIDTH {
        for lz in 0..WIDTH {
            let sky_floor = world
                .get_chunk(chunk_x, chunk_z)
                .unwrap()
                .get_height_value(lx as u32, lz as u32);
            let x = min_x + lx as i32;
            let z = min_z + lz as i32;

            for ly in 0..HEIGHT {
                let y = ly as i32;
                let chunk = world.get_chunk_mut(chunk_x, chunk_z).unwrap();
                if ly as u8 >= sky_floor {
                    chunk.set_sky_light(lx as u32, ly as u32, lz as u32, MAX_LEVEL);
                    if sky_can_spread(chunk, lx, ly, lz, sky_floor) {
                        sky.seed(BlockPos::new(x, y, z));
                    }
                }
                let emitted = emission(chunk.get_block(lx as u32, ly as u32, lz as u32));
                if emitted > 0 {
                    chunk.set_block_light(lx as u32, ly as u32, lz as u32, emitted);
                    lamps.seed(BlockPos::new(x, y, z));
                }
            }
        }
    }

    seed_border(&mut sky, world, chunk_x, chunk_z);
    seed_border(&mut lamps, world, chunk_x, chunk_z);

    sky.run(world);
    lamps.run(world);
}
