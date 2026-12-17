//! Port of `src/world/light.zig`.
//!
//! The lighting engine: per-block opacity and emission, the brightness ramp,
//! and the flood fill that relights a chunk (sky light and block light),
//! including light borrowed across chunk borders.
//!
//! The block registry, the chunk storage and the terrain generator are the
//! real workspace ports (`rosebed-block`, `rosebed-chunk`, `rosebed-terrain`).
//! The engine is generic over [`LightWorld`]; the [`world`] module is a small
//! in-memory container that implements it for the tests.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_chunk::nibble_array::NibbleArray;
use rosebed_core::world::block_pos::BlockPos;

/// The world surface the lighting engine needs.
///
/// Exactly the accessors `light.zig` calls on `World`: block ids, the two
/// light layers, chunk storage (for the per-chunk height map and the border
/// handoff), the daytime sky-light subtraction and the brightness table.
/// `rosebed-world` implements this for its `World`, and the local test
/// container in [`world`] implements it too, so the engine never has to know
/// which world type drives it.
pub trait LightWorld {
    fn get_block(&self, pos: BlockPos) -> Block;
    fn get_sky_light(&self, pos: BlockPos) -> u8;
    fn set_sky_light(&mut self, pos: BlockPos, value: u8);
    fn get_block_light(&self, pos: BlockPos) -> u8;
    fn set_block_light(&mut self, pos: BlockPos, value: u8);
    fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk>;
    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk>;
    fn skylight_subtracted(&self) -> u8;
    fn brightness(&self, level: u8) -> f32;
}

pub mod world {
    // Test container for the light engine.
    //
    // A minimal in-memory world that implements [`super::LightWorld`] on top
    // of the real `rosebed-chunk`/`rosebed-block` types, plus the terrain
    // generation helpers the generator test needs. `rosebed-world` is the
    // production implementation of the same trait.

    use std::collections::{HashMap, HashSet};

    use rosebed_block::block::Block;
    use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_terrain::shim::chunk::Chunk as GeneratorChunk;
    use rosebed_terrain::shim::world::World as GeneratorWorld;
    use rosebed_terrain::terrain_generator::TerrainGenerator;

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn floor_mod(value: i32, divisor: i32) -> i32 {
        value.rem_euclid(divisor)
    }

    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
        decorated: HashSet<(i32, i32)>,
        pub skylight_subtracted: u8,
        pub brightness: [f32; 16],
    }

    impl Default for World {
        fn default() -> World {
            World::new()
        }
    }

    impl World {
        pub fn new() -> World {
            World {
                chunks: HashMap::new(),
                decorated: HashSet::new(),
                skylight_subtracted: 0,
                brightness: super::BRIGHTNESS_TABLE,
            }
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&(chunk_x, chunk_z))
        }

        pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            self.chunks.get_mut(&(chunk_x, chunk_z))
        }

        pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
            self.chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= HEIGHT as i32 {
                return Block::air;
            }
            let chunk = match self
                .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return Block::air,
            };
            chunk.get_block(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
            )
        }

        pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 {
                return 0;
            }
            if pos.y >= HEIGHT as i32 {
                return 15;
            }
            let chunk = match self
                .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_sky_light(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
            )
        }

        pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= HEIGHT as i32 {
                return;
            }
            let chunk = match self
                .get_chunk_mut(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_sky_light(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
                value,
            );
        }

        pub fn get_block_light(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= HEIGHT as i32 {
                return 0;
            }
            let chunk = match self
                .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_light(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
            )
        }

        pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= HEIGHT as i32 {
                return;
            }
            let chunk = match self
                .get_chunk_mut(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block_light(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
                value,
            );
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= HEIGHT as i32 {
                return 0;
            }
            let chunk = match self
                .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_metadata(
                floor_mod(pos.x, WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, WIDTH as i32) as u32,
            )
        }

        pub fn is_decorated(&self, chunk_x: i32, chunk_z: i32) -> bool {
            self.decorated.contains(&(chunk_x, chunk_z))
        }

        pub fn get_or_generate_chunk(
            &mut self,
            generator: &TerrainGenerator,
            chunk_x: i32,
            chunk_z: i32,
        ) -> &mut Chunk {
            if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
                let mut chunk = Chunk::init(chunk_x, chunk_z);
                generate_shape(generator, &mut chunk);
                super::generate_skylight_map(&mut chunk);
                self.chunks.insert((chunk_x, chunk_z), chunk);
            }
            self.chunks.get_mut(&(chunk_x, chunk_z)).unwrap()
        }

        pub fn step_decorate(
            &mut self,
            generator: &TerrainGenerator,
            chunk_x: i32,
            chunk_z: i32,
        ) -> DecorateStep {
            if self.is_decorated(chunk_x, chunk_z) {
                return DecorateStep::Done;
            }

            for dx in -1..=1 {
                for dz in -1..=1 {
                    if self.get_chunk(chunk_x + dx, chunk_z + dz).is_some() {
                        continue;
                    }
                    self.get_or_generate_chunk(generator, chunk_x + dx, chunk_z + dz);
                    return DecorateStep::Generated;
                }
            }

            decorate_chunk(generator, self, chunk_x, chunk_z);
            self.decorated.insert((chunk_x, chunk_z));
            super::relight_chunk(self, chunk_x, chunk_z);
            DecorateStep::Decorated
        }

        pub fn ensure_decorated(
            &mut self,
            generator: &TerrainGenerator,
            chunk_x: i32,
            chunk_z: i32,
        ) {
            loop {
                let step = self.step_decorate(generator, chunk_x, chunk_z);
                if step != DecorateStep::Generated {
                    return;
                }
            }
        }
    }

    impl super::LightWorld for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            World::get_block(self, pos)
        }

        fn get_sky_light(&self, pos: BlockPos) -> u8 {
            World::get_sky_light(self, pos)
        }

        fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
            World::set_sky_light(self, pos, value);
        }

        fn get_block_light(&self, pos: BlockPos) -> u8 {
            World::get_block_light(self, pos)
        }

        fn set_block_light(&mut self, pos: BlockPos, value: u8) {
            World::set_block_light(self, pos, value);
        }

        fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            World::get_chunk(self, chunk_x, chunk_z)
        }

        fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            World::get_chunk_mut(self, chunk_x, chunk_z)
        }

        fn skylight_subtracted(&self) -> u8 {
            self.skylight_subtracted
        }

        fn brightness(&self, level: u8) -> f32 {
            self.brightness[level as usize]
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum DecorateStep {
        Generated,
        Decorated,
        Done,
    }

    /// Run the real `rosebed-terrain` shape pass on a real [`Chunk`].
    ///
    /// PORT-STUB: `TerrainGenerator::generate_shape` is typed against
    /// `rosebed-terrain`'s `shim::chunk::Chunk`, a compatibility adapter over
    /// the real `rosebed_chunk::chunk::Chunk` that only keeps the `Chunk::new`
    /// constructor name. The column is mirrored into the adapter, generated by
    /// the real pass and cloned back; the generator is the real port and no
    /// generation logic is local.
    pub fn generate_shape(generator: &TerrainGenerator, chunk: &mut Chunk) {
        let mut mirror = GeneratorChunk::new(chunk.x, chunk.z);
        *mirror = chunk.clone();
        generator.generate_shape(&mut mirror);
        *chunk = (*mirror).clone();
    }

    /// Run the real `rosebed-terrain` decoration pass over the chunks of a
    /// light [`World`].
    ///
    /// PORT-STUB: the generator decorates `rosebed-terrain`'s local
    /// `shim::world::World`. The real `rosebed_world::World` cannot be used
    /// here: `rosebed-world` depends on `rosebed-light`, so importing it would
    /// be a dependency cycle, and `rosebed-terrain` sits below both. The 3x3
    /// neighborhood around the decorated chunk is mirrored into that shim,
    /// decorated by the real pass and cloned back; the generator does the
    /// actual work.
    pub fn decorate_chunk(
        generator: &TerrainGenerator,
        world_map: &mut World,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        let mut mirror = GeneratorWorld::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(chunk) = world_map.get_chunk(chunk_x + dx, chunk_z + dz) else {
                    continue;
                };
                let target = mirror.create_chunk(chunk.x, chunk.z);
                **target = chunk.clone();
            }
        }

        let _ = generator.decorate_chunk(&mut mirror, chunk_x, chunk_z);

        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(source) = mirror.get_chunk(chunk_x + dx, chunk_z + dz) else {
                    continue;
                };
                if let Some(target) = world_map.get_chunk_mut(chunk_x + dx, chunk_z + dz) {
                    *target = (**source).clone();
                }
            }
        }
    }
}

pub const MAX_LEVEL: u8 = 15;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

pub fn column_sky_light<T: LightWorld + ?Sized>(world_map: &T, pos: BlockPos) -> i32 {
    let mut value: i32 = 15;
    let mut above: i32 = 127;
    while above > pos.y {
        value -= opacity(world_map.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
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

pub const fn brightness_table(ambient: f32) -> [f32; 16] {
    let mut table = [0.0f32; 16];
    let mut level: usize = 0;
    while level < 16 {
        let darkness = 1.0 - level as f32 / 15.0;
        table[level] = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        level += 1;
    }
    table
}

pub const BRIGHTNESS_TABLE: [f32; 16] = brightness_table(0.05);

fn stored_level_at<T: LightWorld + ?Sized>(world_map: &T, pos: BlockPos) -> u8 {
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

pub fn level_at<T: LightWorld + ?Sized>(world_map: &T, pos: BlockPos) -> u8 {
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

pub fn brightness_at<T: LightWorld + ?Sized>(
    world_map: &T,
    pos: BlockPos,
    minimum: u8,
) -> f32 {
    world_map.brightness(level_at(world_map, pos).max(minimum))
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
}

pub fn generate_height_map(chunk: &mut Chunk) {
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y: usize = HEIGHT - 1;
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
    queue: Vec<BlockPos>,
    kind: Kind,
    min_x: i32,
    min_z: i32,
}

impl Propagation {
    fn get<T: LightWorld + ?Sized>(&self, world_map: &T, pos: BlockPos) -> u8 {
        match self.kind {
            Kind::Sky => world_map.get_sky_light(pos),
            Kind::Block => world_map.get_block_light(pos),
        }
    }

    fn set<T: LightWorld + ?Sized>(&self, world_map: &mut T, pos: BlockPos, value: u8) {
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

    fn run<T: LightWorld + ?Sized>(&mut self, world_map: &mut T) {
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

pub fn relight_chunk<T: LightWorld + ?Sized>(world_map: &mut T, chunk_x: i32, chunk_z: i32) {
    if world_map.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }

    {
        let chunk = world_map.get_chunk_mut(chunk_x, chunk_z).unwrap();
        generate_height_map(chunk);
        chunk.sky_light = NibbleArray::default();
        chunk.block_light = NibbleArray::default();
    }

    let min_x = chunk_x * WIDTH as i32;
    let min_z = chunk_z * WIDTH as i32;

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
        let chunk = world_map.get_chunk_mut(chunk_x, chunk_z).unwrap();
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
    }

    seed_border(world_map, &mut sky, chunk_x, chunk_z);
    seed_border(world_map, &mut lamps, chunk_x, chunk_z);

    sky.run(world_map);
    lamps.run(world_map);
}

struct Side {
    chunk_x: i32,
    chunk_z: i32,
    local_x: Option<usize>,
    local_z: Option<usize>,
}

fn seed_border<T: LightWorld + ?Sized>(
    world_map: &T,
    propagation: &mut Propagation,
    chunk_x: i32,
    chunk_z: i32,
) {
    let last = WIDTH - 1;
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
        let neighbor = match world_map.get_chunk(side.chunk_x, side.chunk_z) {
            Some(chunk) => chunk,
            None => continue,
        };
        let origin_x = side.chunk_x * WIDTH as i32;
        let origin_z = side.chunk_z * WIDTH as i32;

        for along in 0..WIDTH {
            let lx = side.local_x.unwrap_or(along);
            let lz = side.local_z.unwrap_or(along);
            for ly in 0..HEIGHT {
                let level = match propagation.kind {
                    Kind::Sky => neighbor.get_sky_light(lx as u32, ly as u32, lz as u32),
                    Kind::Block => neighbor.get_block_light(lx as u32, ly as u32, lz as u32),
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

#[cfg(test)]
mod tests {
    use super::world::World;
    use super::*;
    use rosebed_block::block::door_top_bit;
    use rosebed_terrain::terrain_generator::TerrainGenerator;

    #[test]
    fn light_opacity_follows_is_opaque_cube_not_the_material() {
        assert_eq!(0, opacity(Block::bed));
        assert_eq!(0, opacity(Block::glass));
        assert_eq!(0, opacity(Block::cactus));
        assert_eq!(0, opacity(Block::door_wood));
        assert_eq!(0, opacity(Block::cake));
        assert_eq!(0, opacity(Block::sign_post));
        assert_eq!(0, opacity(Block::pressure_plate_stone));
        assert_eq!(0, opacity(Block::piston_moving));
        assert_eq!(0, opacity(Block::mob_spawner));
    }

    #[test]
    fn an_open_column_is_fully_sky_lit_down_to_the_ground() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                }
            }
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(15, world_map.get_sky_light(BlockPos::new(4, 1, 4)));
        assert_eq!(15, world_map.get_sky_light(BlockPos::new(4, 64, 4)));
        assert_eq!(0, world_map.get_sky_light(BlockPos::new(4, 0, 4)));
    }

    #[test]
    fn sky_light_decays_by_one_per_block_sideways_under_an_overhang() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                    if x > 0 {
                        chunk.set_block(x as u32, 2, z as u32, Block::stone);
                    }
                }
            }
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(15, world_map.get_sky_light(BlockPos::new(0, 1, 8)));
        assert_eq!(14, world_map.get_sky_light(BlockPos::new(1, 1, 8)));
        assert_eq!(13, world_map.get_sky_light(BlockPos::new(2, 1, 8)));
        assert_eq!(12, world_map.get_sky_light(BlockPos::new(3, 1, 8)));
    }

    #[test]
    fn water_dims_the_sky_light_passing_through_it() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                    chunk.set_block(x as u32, 1, z as u32, Block::stationary_water);
                    chunk.set_block(x as u32, 2, z as u32, Block::stationary_water);
                }
            }
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(15, world_map.get_sky_light(BlockPos::new(8, 3, 8)));
        assert_eq!(12, world_map.get_sky_light(BlockPos::new(8, 2, 8)));
        assert_eq!(9, world_map.get_sky_light(BlockPos::new(8, 1, 8)));
    }

    #[test]
    fn lava_lights_a_sealed_cave_and_nothing_lights_an_empty_one() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..8 {
                        chunk.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
            chunk.set_block(4, 4, 4, Block::air);
            chunk.set_block(5, 4, 4, Block::air);
            chunk.set_block(6, 4, 4, Block::air);
        }

        relight_chunk(&mut world_map, 0, 0);
        assert_eq!(0, world_map.get_block_light(BlockPos::new(5, 4, 4)));

        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block(4, 4, 4, Block::flowing_lava);
        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(15, world_map.get_block_light(BlockPos::new(4, 4, 4)));
        assert_eq!(14, world_map.get_block_light(BlockPos::new(5, 4, 4)));
        assert_eq!(13, world_map.get_block_light(BlockPos::new(6, 4, 4)));
    }

    #[test]
    fn glowstone_and_fire_light_the_nether_the_way_lava_does() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..8 {
                        chunk.set_block(x as u32, y, z as u32, Block::netherrack);
                    }
                }
            }
            chunk.set_block(4, 4, 4, Block::glowstone);
            chunk.set_block(5, 4, 4, Block::air);
            chunk.set_block(6, 4, 4, Block::air);
            chunk.set_block(7, 4, 4, Block::fire);
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(15, world_map.get_block_light(BlockPos::new(4, 4, 4)));
        assert_eq!(15, world_map.get_block_light(BlockPos::new(7, 4, 4)));
        assert_eq!(14, world_map.get_block_light(BlockPos::new(5, 4, 4)));
        assert_eq!(14, world_map.get_block_light(BlockPos::new(6, 4, 4)));
    }

    #[test]
    fn light_crosses_a_chunk_seam_from_an_already_lit_neighbor() {
        let mut world_map = World::new();
        {
            let open = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..2 {
                        open.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
        }
        {
            let roofed = world_map.create_chunk(1, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..2 {
                        roofed.set_block(x as u32, y, z as u32, Block::stone);
                    }
                    roofed.set_block(x as u32, 3, z as u32, Block::stone);
                }
            }
        }

        relight_chunk(&mut world_map, 0, 0);
        relight_chunk(&mut world_map, 1, 0);

        assert_eq!(15, world_map.get_sky_light(BlockPos::new(15, 2, 8)));
        assert_eq!(14, world_map.get_sky_light(BlockPos::new(16, 2, 8)));
        assert_eq!(13, world_map.get_sky_light(BlockPos::new(17, 2, 8)));
    }

    #[test]
    fn a_generated_chunk_is_lit_down_to_its_surface_and_dark_at_bedrock() {
        let generator = TerrainGenerator::new(1);
        let mut world_map = World::new();
        world_map.ensure_decorated(&generator, 0, 0);

        let chunk = world_map.get_chunk(0, 0).unwrap();
        let mut lit_surfaces: u32 = 0;
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let surface = chunk.get_height_value(x as u32, z as u32);
                assert!(surface > 0);
                if world_map.get_sky_light(BlockPos::new(x as i32, surface as i32, z as i32))
                    == MAX_LEVEL
                {
                    lit_surfaces += 1;
                }
                assert_eq!(0, world_map.get_sky_light(BlockPos::new(x as i32, 1, z as i32)));
            }
        }
        assert_eq!((WIDTH * WIDTH) as u32, lit_surfaces);
    }

    #[test]
    fn bridged_decoration_keeps_every_block_and_metadata_value_the_generator_writes() {
        let generator = TerrainGenerator::new(1);

        let mut bridged = World::new();
        bridged.ensure_decorated(&generator, 0, 0);

        let mut direct = rosebed_terrain::shim::world::World::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let chunk = direct.create_chunk(dx, dz);
                generator.generate_shape(chunk);
                super::generate_skylight_map(chunk);
            }
        }
        generator.decorate_chunk(&mut direct, 0, 0).unwrap();

        for dx in -1..=1 {
            for dz in -1..=1 {
                let ported = bridged.get_chunk(dx, dz).unwrap();
                let expected = direct.get_chunk(dx, dz).unwrap();
                for x in 0..WIDTH as u32 {
                    for z in 0..WIDTH as u32 {
                        for y in 0..HEIGHT as u32 {
                            assert_eq!(
                                ported.get_block(x, y, z),
                                expected.get_block(x, y, z),
                                "block at ({dx},{dz}) {x},{y},{z}"
                            );
                            assert_eq!(
                                ported.get_block_metadata(x, y, z),
                                expected.get_block_metadata(x, y, z),
                                "metadata at ({dx},{dz}) {x},{y},{z}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_torch_lights_the_block_it_sits_in_and_fades_by_one_per_step() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..12 {
                        chunk.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
            chunk.set_block(8, 12, 8, Block::torch);
            chunk.set_block_metadata(8, 12, 8, 5);
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(14, world_map.get_block_light(BlockPos::new(8, 12, 8)));
        assert_eq!(13, world_map.get_block_light(BlockPos::new(9, 12, 8)));
        assert_eq!(12, world_map.get_block_light(BlockPos::new(10, 12, 8)));
        assert_eq!(0, world_map.get_block_light(BlockPos::new(8, 11, 8)));
    }

    #[test]
    fn a_door_casts_no_shadow_so_daylight_reaches_the_floor_of_the_doorway() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..12 {
                        chunk.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
            chunk.set_block(8, 13, 8, Block::door_wood);
            chunk.set_block_metadata(8, 13, 8, 1 | door_top_bit);
            chunk.set_block(8, 12, 8, Block::door_wood);
            chunk.set_block_metadata(8, 12, 8, 1);
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(0, opacity(Block::door_wood));
        assert_eq!(MAX_LEVEL, world_map.get_sky_light(BlockPos::new(8, 12, 8)));
        assert_eq!(MAX_LEVEL, world_map.get_sky_light(BlockPos::new(8, 13, 8)));
    }

    #[test]
    fn a_stair_borrows_light_from_around_it_instead_of_the_darkness_in_its_own_cell() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                }
            }
            chunk.set_block(8, 1, 8, Block::stairs_cobblestone);
        }
        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(0, stored_level_at(&world_map, BlockPos::new(8, 1, 8)));
        assert_eq!(MAX_LEVEL, level_at(&world_map, BlockPos::new(8, 1, 8)));
        assert!(brightness_at(&world_map, BlockPos::new(8, 1, 8), 0) > 0.9);
    }

    #[test]
    fn a_slab_borrows_light_the_same_way_but_a_double_slab_keeps_its_own_darkness() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                }
            }
            chunk.set_block(8, 1, 8, Block::slab);
            chunk.set_block(10, 1, 10, Block::slab_double);
        }
        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(MAX_LEVEL, level_at(&world_map, BlockPos::new(8, 1, 8)));
        assert_eq!(0, level_at(&world_map, BlockPos::new(10, 1, 10)));
    }

    #[test]
    fn a_stair_sealed_away_from_the_sky_borrows_only_the_dark_around_it() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..=3 {
                        chunk.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
            chunk.set_block(8, 2, 8, Block::stairs_wood);
        }
        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(0, level_at(&world_map, BlockPos::new(8, 2, 8)));

        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block(9, 2, 8, Block::torch);
        relight_chunk(&mut world_map, 0, 0);
        assert!(level_at(&world_map, BlockPos::new(8, 2, 8)) > 0);
    }

    #[test]
    fn a_stair_never_borrows_light_from_the_block_beneath_it() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..=4 {
                        chunk.set_block(x as u32, y, z as u32, Block::stone);
                    }
                }
            }
            chunk.set_block(8, 3, 8, Block::stairs_wood);
            chunk.set_block(8, 2, 8, Block::torch);
        }
        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(14, world_map.get_block_light(BlockPos::new(8, 2, 8)));
        assert_eq!(0, level_at(&world_map, BlockPos::new(8, 3, 8)));
    }

    #[test]
    fn a_pressure_plate_lets_daylight_through_instead_of_casting_a_shadow_under_itself() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                }
            }
            chunk.set_block(8, 1, 8, Block::pressure_plate_stone);
        }

        relight_chunk(&mut world_map, 0, 0);

        assert_eq!(
            MAX_LEVEL,
            world_map.get_sky_light(BlockPos::new(8, 1, 8))
        );
        assert_eq!(
            BRIGHTNESS_TABLE[MAX_LEVEL as usize],
            brightness_at(&world_map, BlockPos::new(8, 1, 8), 0)
        );
    }
}
