//! PORT-STUB: `src/world/light.zig`, limited to what the mesher asks for:
//! `emission`, `brightnessTable`/`brightness_table`, `levelAt`,
//! `brightnessAt`, the height map and skylight map, and `relightChunk`.
//!
//! The Zig code runs the two propagation queues (sky and block light) side by
//! side over one mutable world pointer; the port fills both queues in one scan
//! and then drains them one after the other. The two light kinds never read
//! each other, so the result is identical.

use rosebed_core::world::block_pos::BlockPos;

use super::LightSource;
use super::block::Block;
use super::chunk::{Chunk, HEIGHT, WIDTH};
use super::world::World;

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

pub const fn brightness_table(ambient: f32) -> [f32; 16] {
    let mut table = [0.0f32; 16];
    let mut level = 0;
    while level < 16 {
        let darkness = 1.0 - level as f32 / 15.0;
        table[level] = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        level += 1;
    }
    table
}

pub const BRIGHTNESS_TABLE: [f32; 16] = brightness_table(0.05);

fn stored_level_at(world_map: &impl LightSource, pos: BlockPos) -> u8 {
    let sky = world_map
        .get_sky_light(pos)
        .saturating_sub(world_map.skylight_subtracted());
    sky.max(world_map.get_block_light(pos))
}

fn borrows_neighbor_light(id: Block) -> bool {
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world_map: &impl LightSource, pos: BlockPos) -> u8 {
    if !borrows_neighbor_light(world_map.get_block(pos)) {
        return stored_level_at(world_map, pos);
    }
    let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
    level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
    level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
    level
}

pub fn brightness_at(world_map: &impl LightSource, pos: BlockPos, minimum: u8) -> f32 {
    world_map.brightness()[level_at(world_map, pos).max(minimum) as usize]
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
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
            let mut level: i32 = i32::from(MAX_LEVEL);
            let mut y: i32 = HEIGHT as i32 - 1;
            loop {
                level -= i32::from(opacity(chunk.get_block(x as u32, y as u32, z as u32)));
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

struct Propagation {
    queue: Vec<BlockPos>,
    kind: Kind,
    min_x: i32,
    min_z: i32,
}

impl Propagation {
    fn new(kind: Kind, min_x: i32, min_z: i32) -> Propagation {
        Propagation {
            queue: Vec::new(),
            kind,
            min_x,
            min_z,
        }
    }

    fn get(&self, world_map: &World, pos: BlockPos) -> u8 {
        match self.kind {
            Kind::Sky => world_map.get_sky_light(pos),
            Kind::Block => world_map.get_block_light(pos),
        }
    }

    fn set(&self, world_map: &mut World, pos: BlockPos, value: u8) {
        match self.kind {
            Kind::Sky => world_map.set_sky_light(pos, value),
            Kind::Block => world_map.set_block_light(pos, value),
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

    fn run(&mut self, world_map: &mut World) {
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
            let level = self.get(world_map, node);
            if level <= 1 {
                continue;
            }

            for offset in OFFSETS {
                let next = node.offset(offset[0], offset[1], offset[2]);
                if !self.inside(next) {
                    continue;
                }

                let cost = spread_cost(world_map.get_block(next));
                if level <= cost {
                    continue;
                }

                let spread: u8 = level - cost;
                if spread <= self.get(world_map, next) {
                    continue;
                }

                self.set(world_map, next, spread);
                self.seed(next);
            }
        }
    }
}

fn sky_can_spread(chunk: &Chunk, lx: usize, ly: usize, lz: usize, sky_floor: u8) -> bool {
    if ly == usize::from(sky_floor) {
        return true;
    }
    let last = WIDTH - 1;
    if lx > 0 && chunk.get_height_value((lx - 1) as u32, lz as u32) as usize > ly {
        return true;
    }
    if lx < last && chunk.get_height_value((lx + 1) as u32, lz as u32) as usize > ly {
        return true;
    }
    if lz > 0 && chunk.get_height_value(lx as u32, (lz - 1) as u32) as usize > ly {
        return true;
    }
    if lz < last && chunk.get_height_value(lx as u32, (lz + 1) as u32) as usize > ly {
        return true;
    }
    false
}

pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
    if world_map.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }
    generate_height_map(world_map.get_chunk_mut(chunk_x, chunk_z).unwrap());

    {
        let chunk = world_map.get_chunk_mut(chunk_x, chunk_z).unwrap();
        chunk.sky_light = Default::default();
        chunk.block_light = Default::default();
    }

    let min_x = chunk_x * WIDTH as i32;
    let min_z = chunk_z * WIDTH as i32;

    let mut sky = Propagation::new(Kind::Sky, min_x, min_z);
    let mut lamps = Propagation::new(Kind::Block, min_x, min_z);

    for lx in 0..WIDTH {
        for lz in 0..WIDTH {
            let sky_floor = world_map
                .get_chunk(chunk_x, chunk_z)
                .unwrap()
                .get_height_value(lx as u32, lz as u32);
            let x = min_x + lx as i32;
            let z = min_z + lz as i32;

            for ly in 0..HEIGHT {
                let y = ly as i32;
                if ly >= usize::from(sky_floor) {
                    world_map.set_sky_light(BlockPos::new(x, y, z), MAX_LEVEL);
                    let can_spread = {
                        let chunk = world_map.get_chunk(chunk_x, chunk_z).unwrap();
                        sky_can_spread(chunk, lx, ly, lz, sky_floor)
                    };
                    if can_spread {
                        sky.seed(BlockPos::new(x, y, z));
                    }
                }
                let emitted = {
                    let chunk = world_map.get_chunk(chunk_x, chunk_z).unwrap();
                    emission(chunk.get_block(lx as u32, ly as u32, lz as u32))
                };
                if emitted > 0 {
                    world_map.set_block_light(BlockPos::new(x, y, z), emitted);
                    lamps.seed(BlockPos::new(x, y, z));
                }
            }
        }
    }

    seed_border(&mut sky, world_map, chunk_x, chunk_z);
    seed_border(&mut lamps, world_map, chunk_x, chunk_z);

    sky.run(world_map);
    lamps.run(world_map);
}

struct Side {
    chunk_x: i32,
    chunk_z: i32,
    local_x: Option<u32>,
    local_z: Option<u32>,
}

fn seed_border(propagation: &mut Propagation, world_map: &World, chunk_x: i32, chunk_z: i32) {
    let last = (WIDTH - 1) as u32;
    let sides = [
        Side {
            chunk_x: chunk_x - 1,
            chunk_z,
            local_x: Some(last),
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
            local_z: Some(last),
        },
        Side {
            chunk_x,
            chunk_z: chunk_z + 1,
            local_x: None,
            local_z: Some(0),
        },
    ];

    for side in sides {
        let Some(neighbor) = world_map.get_chunk(side.chunk_x, side.chunk_z) else {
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
