//! Port of `src/world/light.zig`.
//!
//! The lighting engine: per-block opacity and emission, the brightness ramp,
//! and the flood fill that relights a chunk (sky light and block light),
//! including light borrowed across chunk borders.
//!
//! `block.zig`, `Chunk.zig`, `World.zig` and `gen/TerrainGenerator.zig` are
//! being ported in parallel, so this file carries local shims for exactly the
//! pieces `light.zig` touches. Each shim is marked `PORT-STUB`; swap them for
//! the real crates once they land.

use rosebed_core::world::block_pos::BlockPos;

pub mod block {
    // PORT-STUB: minimal stand-in for `src/world/block.zig`.
    //
    // Only the block ids `light.zig` names, the material classification that
    // feeds `isOpaqueCube`, and the vanilla opaque-cube rules are ported.

    /// The subset of Zig's non-exhaustive `Block = enum(u8)` that lighting
    /// references. Tags keep the Zig names and backing values.
    #[allow(non_camel_case_types)]
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    #[repr(u8)]
    pub enum Block {
        air = 0,
        stone = 1,
        flowing_water = 8,
        stationary_water = 9,
        flowing_lava = 10,
        stationary_lava = 11,
        leaves = 18,
        glass = 20,
        bed = 26,
        web = 30,
        piston_moving = 36,
        slab_double = 43,
        slab = 44,
        torch = 50,
        fire = 51,
        mob_spawner = 52,
        stairs_wood = 53,
        farmland = 60,
        burning_furnace = 62,
        sign_post = 63,
        door_wood = 64,
        stairs_cobblestone = 67,
        pressure_plate_stone = 70,
        ore_redstone_glowing = 74,
        torch_redstone_on = 76,
        ice = 79,
        cactus = 81,
        netherrack = 87,
        glowstone = 89,
        portal = 90,
        cake = 92,
        repeater_on = 94,
        locked_chest = 95,
    }

    /// The subset of `block.Material` needed by the shimmed block ids.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Material {
        Air,
        Fire,
        Portal,
        Rock,
        Wood,
        Leaves,
        Web,
        Glass,
        Ice,
        Cactus,
        Cloth,
        Cake,
        Piston,
        Circuits,
        Water,
        Lava,
        Ground,
    }

    impl Material {
        /// `Material.blocksGrass`.
        pub fn blocks_grass(self) -> bool {
            !matches!(
                self,
                Material::Air | Material::Fire | Material::Portal | Material::Circuits
            )
        }

        /// `Material.isLiquid`.
        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Water | Material::Lava)
        }
    }

    impl Block {
        /// `Block.material`, via the vanilla material table.
        pub fn material(self) -> Material {
            match self {
                Block::air => Material::Air,
                Block::stone => Material::Rock,
                Block::flowing_water | Block::stationary_water => Material::Water,
                Block::flowing_lava | Block::stationary_lava => Material::Lava,
                Block::leaves => Material::Leaves,
                Block::glass => Material::Glass,
                Block::bed => Material::Cloth,
                Block::web => Material::Web,
                Block::piston_moving => Material::Piston,
                Block::slab_double | Block::slab => Material::Rock,
                Block::torch | Block::torch_redstone_on | Block::repeater_on => Material::Circuits,
                Block::fire => Material::Fire,
                Block::mob_spawner | Block::glowstone | Block::ore_redstone_glowing => Material::Rock,
                Block::stairs_wood | Block::sign_post | Block::door_wood | Block::locked_chest => {
                    Material::Wood
                }
                Block::farmland => Material::Ground,
                Block::burning_furnace | Block::pressure_plate_stone => Material::Rock,
                Block::stairs_cobblestone => Material::Rock,
                Block::ice => Material::Ice,
                Block::cactus => Material::Cactus,
                Block::netherrack => Material::Rock,
                Block::portal => Material::Portal,
                Block::cake => Material::Cake,
            }
        }

        /// `Block.isOpaqueCube`: the definition the light engine actually
        /// consults (not the material).
        pub fn is_opaque_cube(self) -> bool {
            match self {
                Block::leaves
                | Block::glass
                | Block::ice
                | Block::cactus
                | Block::door_wood
                | Block::cake
                | Block::bed
                | Block::mob_spawner
                | Block::sign_post
                | Block::web
                | Block::farmland
                | Block::stairs_wood
                | Block::stairs_cobblestone
                | Block::slab
                | Block::pressure_plate_stone
                | Block::piston_moving => false,
                _ => {
                    let material = self.material();
                    material.blocks_grass() && !material.is_liquid()
                }
            }
        }
    }

    /// `block.door_top_bit`.
    #[allow(non_upper_case_globals)]
    pub const door_top_bit: u8 = 8;
}

pub mod chunk {
    // PORT-STUB: minimal stand-in for `src/world/Chunk.zig` and
    // `src/world/NibbleArray.zig`.
    //
    // The 16x128x16 column with the same block indexing as the original, the
    // nibble arrays backing metadata and light, and the height map.

    use super::block::Block;

    pub const WIDTH: usize = 16;
    pub const HEIGHT: usize = 128;
    pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

    /// `NibbleArray`: two 4-bit values per byte, indexed like the block array.
    pub struct NibbleArray {
        data: Box<[u8; VOLUME / 2]>,
    }

    impl Default for NibbleArray {
        fn default() -> NibbleArray {
            NibbleArray {
                data: Box::new([0; VOLUME / 2]),
            }
        }
    }

    impl NibbleArray {
        fn index(x: usize, y: usize, z: usize) -> usize {
            (x << 11) | (z << 7) | y
        }

        pub fn get(&self, x: usize, y: usize, z: usize) -> u8 {
            let i = Self::index(x, y, z);
            let byte = self.data[i >> 1];
            if i & 1 == 0 { byte & 0xF } else { byte >> 4 }
        }

        pub fn set(&mut self, x: usize, y: usize, z: usize, value: u8) {
            let i = Self::index(x, y, z);
            let b = i >> 1;
            if i & 1 == 0 {
                self.data[b] = (self.data[b] & 0xF0) | (value & 0xF);
            } else {
                self.data[b] = (self.data[b] & 0x0F) | ((value & 0xF) << 4);
            }
        }
    }

    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Box<[Block; VOLUME]>,
        metadata: NibbleArray,
        pub sky_light: NibbleArray,
        pub block_light: NibbleArray,
        height_map: [u8; WIDTH * WIDTH],
    }

    impl Chunk {
        pub fn new(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: Box::new([Block::air; VOLUME]),
                metadata: NibbleArray::default(),
                sky_light: NibbleArray::default(),
                block_light: NibbleArray::default(),
                height_map: [0; WIDTH * WIDTH],
            }
        }

        fn block_index(x: usize, y: usize, z: usize) -> usize {
            (x << 11) | (z << 7) | y
        }

        pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
            self.blocks[Self::block_index(x, y, z)]
        }

        pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: Block) {
            self.blocks[Self::block_index(x, y, z)] = id;
        }

        pub fn get_block_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
            self.metadata.get(x, y, z)
        }

        pub fn set_block_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
            self.metadata.set(x, y, z, value);
        }

        fn height_map_index(x: usize, z: usize) -> usize {
            (z << 4) | x
        }

        pub fn get_height_value(&self, x: usize, z: usize) -> u8 {
            self.height_map[Self::height_map_index(x, z)]
        }

        pub fn set_height_value(&mut self, x: usize, z: usize, value: u8) {
            self.height_map[Self::height_map_index(x, z)] = value;
        }

        pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> u8 {
            self.sky_light.get(x, y, z)
        }

        pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
            self.sky_light.set(x, y, z, value);
        }

        pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> u8 {
            self.block_light.get(x, y, z)
        }

        pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
            self.block_light.set(x, y, z, value);
        }
    }
}

pub mod world {
    // PORT-STUB: minimal stand-in for `src/world/World.zig` and
    // `src/world/gen/TerrainGenerator.zig`.
    //
    // Only the accessors `light.zig` calls are ported, with the same
    // out-of-range light rules, plus just enough chunk generation and
    // decoration to run the generated-chunk light test.

    use std::collections::{HashMap, HashSet};

    use rosebed_core::world::block_pos::BlockPos;

    use super::block::Block;
    use super::chunk::{Chunk, HEIGHT, WIDTH};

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
                .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                floor_mod(pos.x, WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, WIDTH as i32) as usize,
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
                let mut chunk = Chunk::new(chunk_x, chunk_z);
                generator.generate_shape(&mut chunk);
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

            generator.decorate_chunk(self, chunk_x, chunk_z);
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

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum DecorateStep {
        Generated,
        Decorated,
        Done,
    }

    /// PORT-STUB: stands in for `src/world/gen/TerrainGenerator.zig` with a
    /// deterministic rolling surface, enough for lighting to have a real
    /// terrain column to work on.
    pub struct TerrainGenerator {
        seed: i64,
    }

    impl TerrainGenerator {
        pub fn init(seed: i64) -> TerrainGenerator {
            TerrainGenerator { seed }
        }

        pub fn deinit(&self) {}

        pub fn generate_shape(&self, chunk: &mut Chunk) {
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    let world_x = chunk.x * WIDTH as i32 + x as i32;
                    let world_z = chunk.z * WIDTH as i32 + z as i32;
                    let hill = (world_x * 7 + world_z * 13 + self.seed as i32).rem_euclid(17) as usize;
                    let surface = 60 + hill;
                    for y in 0..HEIGHT {
                        let id = if y < surface { Block::stone } else { Block::air };
                        chunk.set_block(x, y, z, id);
                    }
                }
            }
        }

        pub fn decorate_chunk(&self, _world_map: &mut World, _chunk_x: i32, _chunk_z: i32) {}
    }
}

use block::Block;
use chunk::{Chunk, HEIGHT, WIDTH};
use world::World;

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

pub fn column_sky_light(world_map: &World, pos: BlockPos) -> i32 {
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

fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
    let sky = world_map
        .get_sky_light(pos)
        .saturating_sub(world_map.skylight_subtracted);
    sky.max(world_map.get_block_light(pos))
}

fn borrows_neighbor_light(id: Block) -> bool {
    matches!(
        id,
        Block::slab | Block::stairs_wood | Block::stairs_cobblestone
    )
}

pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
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

pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
    world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
}

fn spread_cost(id: Block) -> u8 {
    opacity(id).max(1)
}

pub fn generate_height_map(chunk: &mut Chunk) {
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y: usize = HEIGHT - 1;
            while y > 0 && opacity(chunk.get_block(x, y - 1, z)) == 0 {
                y -= 1;
            }
            chunk.set_height_value(x, z, y as u8);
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
                level -= opacity(chunk.get_block(x, y as usize, z)) as i32;
                if level > 0 {
                    chunk.set_sky_light(x, y as usize, z, level as u8);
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
    if lx > 0 && chunk.get_height_value(lx - 1, lz) as usize > ly {
        return true;
    }
    if lx < last && chunk.get_height_value(lx + 1, lz) as usize > ly {
        return true;
    }
    if lz > 0 && chunk.get_height_value(lx, lz - 1) as usize > ly {
        return true;
    }
    if lz < last && chunk.get_height_value(lx, lz + 1) as usize > ly {
        return true;
    }
    false
}

pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
    if world_map.get_chunk(chunk_x, chunk_z).is_none() {
        return;
    }

    {
        let chunk = world_map.get_chunk_mut(chunk_x, chunk_z).unwrap();
        generate_height_map(chunk);
        chunk.sky_light = chunk::NibbleArray::default();
        chunk.block_light = chunk::NibbleArray::default();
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
                let sky_floor = chunk.get_height_value(lx, lz);
                let x = min_x + lx as i32;
                let z = min_z + lz as i32;

                for ly in 0..HEIGHT {
                    let y = ly as i32;
                    if ly >= sky_floor as usize {
                        chunk.set_sky_light(lx, ly, lz, MAX_LEVEL);
                        if sky_can_spread(chunk, lx, ly, lz, sky_floor) {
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

fn seed_border(
    world_map: &World,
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

#[cfg(test)]
mod tests {
    use super::*;
    use world::TerrainGenerator;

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
                    chunk.set_block(x, 0, z, Block::stone);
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
                    chunk.set_block(x, 0, z, Block::stone);
                    if x > 0 {
                        chunk.set_block(x, 2, z, Block::stone);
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
                    chunk.set_block(x, 0, z, Block::stone);
                    chunk.set_block(x, 1, z, Block::stationary_water);
                    chunk.set_block(x, 2, z, Block::stationary_water);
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
                        chunk.set_block(x, y, z, Block::stone);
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
                        chunk.set_block(x, y, z, Block::netherrack);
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
                        open.set_block(x, y, z, Block::stone);
                    }
                }
            }
        }
        {
            let roofed = world_map.create_chunk(1, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..2 {
                        roofed.set_block(x, y, z, Block::stone);
                    }
                    roofed.set_block(x, 3, z, Block::stone);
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
        let generator = TerrainGenerator::init(1);
        let mut world_map = World::new();
        world_map.ensure_decorated(&generator, 0, 0);

        let chunk = world_map.get_chunk(0, 0).unwrap();
        let mut lit_surfaces: u32 = 0;
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let surface = chunk.get_height_value(x, z);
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
    fn a_torch_lights_the_block_it_sits_in_and_fades_by_one_per_step() {
        let mut world_map = World::new();
        {
            let chunk = world_map.create_chunk(0, 0);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    for y in 0..12 {
                        chunk.set_block(x, y, z, Block::stone);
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
                        chunk.set_block(x, y, z, Block::stone);
                    }
                }
            }
            chunk.set_block(8, 13, 8, Block::door_wood);
            chunk.set_block_metadata(8, 13, 8, 1 | block::door_top_bit);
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
                    chunk.set_block(x, 0, z, Block::stone);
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
                    chunk.set_block(x, 0, z, Block::stone);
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
                        chunk.set_block(x, y, z, Block::stone);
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
                        chunk.set_block(x, y, z, Block::stone);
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
                    chunk.set_block(x, 0, z, Block::stone);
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
