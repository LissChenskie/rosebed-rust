//! PORT-STUB: local stand-ins for the modules these five entities import.
//!
//! `Entity.zig`, `physics.zig`, `World.zig`, `block.zig`, ... are still being
//! ported in parallel, so this module extracts only the signatures and the
//! behavior the ported files actually reach, from the real Zig sources:
//!
//! - `src/game/Entity.zig` -> [`entity`]
//! - `src/game/physics.zig` -> [`physics`]
//! - `src/world/World.zig`, `Chunk.zig`, `testing.zig` -> [`world`]
//! - `src/world/block.zig` -> [`block`]
//! - `src/world/block_update.zig` -> [`block_update`]
//! - `src/world/entity_nbt.zig` -> [`entity_nbt`]
//! - `src/world/tnt.zig` -> [`tnt`]
//! - the generated `assets` sound table -> [`sound`]
//!
//! Anything that had to be cut down is marked `PORT-STUB:` where it lives.

pub mod block {
    //! PORT-STUB: minimal stand-in for `src/world/block.zig`.
    //!
    //! Only the variants, materials and collision bounds these five entities
    //! (and their tests) can reach are kept, with their real ids.

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Block {
        #[default]
        Air = 0,
        Stone = 1,
        FlowingLava = 10,
        StationaryLava = 11,
        Web = 30,
        Fire = 51,
        SnowLayer = 78,
        Cactus = 81,
        Fence = 85,
        SoulSand = 88,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Material {
        Air,
        Fire,
        Rock,
        Lava,
        Cactus,
        Web,
        Snow,
        Wood,
        Sand,
    }

    impl Material {
        /// The original switch: `air`, `fire`, `portal`, `plants`, `snow` and
        /// `circuits` do not block grass. Only the materials above exist here.
        pub fn blocks_grass(self) -> bool {
            !matches!(self, Material::Air | Material::Fire | Material::Snow)
        }

        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Lava)
        }

        pub fn is_solid(self) -> bool {
            self.blocks_grass() && !self.is_liquid()
        }
    }

    impl Block {
        pub fn material(self) -> Material {
            match self {
                Block::Air => Material::Air,
                Block::Stone => Material::Rock,
                Block::FlowingLava | Block::StationaryLava => Material::Lava,
                Block::Web => Material::Web,
                Block::Fire => Material::Fire,
                Block::SnowLayer => Material::Snow,
                Block::Cactus => Material::Cactus,
                Block::Fence => Material::Wood,
                Block::SoulSand => Material::Sand,
            }
        }

        /// `hasCollision` for this subset: a web is the only exception.
        pub fn has_collision(self) -> bool {
            if self == Block::Web {
                return false;
            }
            self.material().is_solid()
        }

        pub fn slipperiness(self) -> f32 {
            DEFAULT_SLIPPERINESS
        }
    }

    pub const DEFAULT_SLIPPERINESS: f32 = 0.6;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Bounds {
        pub min: [f32; 3],
        pub max: [f32; 3],
    }

    pub const FULL_CUBE: Bounds = Bounds {
        min: [0.0; 3],
        max: [1.0; 3],
    };

    pub const CACTUS_INSET: f32 = 1.0 / 16.0;

    pub const CACTUS_COLLISION_BOUNDS: Bounds = Bounds {
        min: [CACTUS_INSET, 0.0, CACTUS_INSET],
        max: [1.0 - CACTUS_INSET, 1.0 - CACTUS_INSET, 1.0 - CACTUS_INSET],
    };

    pub const SOUL_SAND_SINK: f32 = 2.0 / 16.0;

    pub const SOUL_SAND_COLLISION_BOUNDS: Bounds = Bounds {
        min: [0.0; 3],
        max: [1.0, 1.0 - SOUL_SAND_SINK, 1.0],
    };

    pub const FENCE_COLLISION_BOUNDS: Bounds = Bounds {
        min: [0.0; 3],
        max: [1.0, 1.5, 1.0],
    };

    pub const SNOW_LAYER_COLLISION_BOUNDS: Bounds = Bounds {
        min: [0.0; 3],
        max: [1.0, 0.125, 1.0],
    };

    pub const SOUL_SAND_DRAG: f64 = 0.4;

    pub const WEB_DRAG: f64 = 0.25;
    pub const WEB_VERTICAL_DRAG: f64 = 0.05_f32 as f64;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Side {
        Down,
        Up,
        North,
        South,
        West,
        East,
    }

    impl Side {
        pub fn step(self) -> [i32; 3] {
            match self {
                Side::Down => [0, -1, 0],
                Side::Up => [0, 1, 0],
                Side::North => [0, 0, -1],
                Side::South => [0, 0, 1],
                Side::West => [-1, 0, 0],
                Side::East => [1, 0, 0],
            }
        }
    }

    /// PORT-STUB: `world.Id` is a `block`/`item` union in the original;
    /// nothing these five entities touch constructs the `item` arm.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Id {
        Block(Block),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }
}

pub mod sound {
    //! PORT-STUB: stand-in for the generated `assets` sound table. Only the
    //! sound key is kept because `World.playSoundEffect` has no sink here.

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sound {
        pub key: &'static str,
    }

    pub mod sounds {
        pub mod random {
            pub const FIZZ: super::super::Sound = super::super::Sound { key: "random.fizz" };
        }
    }
}

pub mod tnt {
    //! PORT-STUB: the `src/world/tnt.zig` constant `PrimedTnt` defaults to.
    pub const FUSE_TICKS: i32 = 80;
}

pub mod entity_nbt {
    //! PORT-STUB: minimal stand-in for the `Item` and `Painting` records of
    //! `src/world/entity_nbt.zig`.

    use rosebed_core::math::Vec3;

    use super::block::Stack;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Base {
        pub position: Vec3,
        pub motion: Vec3,
        pub yaw: f32,
        pub pitch: f32,
        pub fall_distance: f32,
        pub fire: i16,
        pub air: i16,
        pub on_ground: bool,
    }

    impl Default for Base {
        fn default() -> Base {
            Base {
                position: Vec3::ZERO,
                motion: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                fall_distance: 0.0,
                fire: 0,
                air: 300,
                on_ground: false,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Item {
        pub base: Base,
        pub stack: Stack,
        pub health: i16,
        pub age: i16,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Painting<'a> {
        pub tile: [i32; 3],
        pub direction: u8,
        pub motive: &'a str,
    }
}

pub mod world {
    //! PORT-STUB: minimal stand-in for `src/world/World.zig`,
    //! `src/world/Chunk.zig` and `src/world/testing.zig`.

    use std::collections::HashMap;

    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    use super::block::Block;
    use super::sound::Sound;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Difficulty {
        Peaceful,
        Easy,
        Normal,
        Hard,
    }

    impl Difficulty {
        pub fn at_least(self, floor: Difficulty) -> bool {
            self as u8 >= floor as u8
        }
    }

    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Vec<Block>,
        metadata: Vec<u8>,
        pub modified: bool,
    }

    impl Chunk {
        pub const WIDTH: i32 = 16;
        pub const HEIGHT: i32 = 128;
        pub const VOLUME: usize = (Self::WIDTH * Self::HEIGHT * Self::WIDTH) as usize;

        pub fn new(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: vec![Block::Air; Self::VOLUME],
                metadata: vec![0; Self::VOLUME],
                modified: false,
            }
        }

        fn block_index(x: u32, y: u32, z: u32) -> usize {
            ((x << 11) | (z << 7) | y) as usize
        }

        pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
            self.blocks[Self::block_index(x, y, z)]
        }

        pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
            self.blocks[Self::block_index(x, y, z)] = id;
            self.modified = true;
        }

        pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
            self.metadata[Self::block_index(x, y, z)]
        }

        pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
            self.metadata[Self::block_index(x, y, z)] = value & 0x0F;
            self.modified = true;
        }
    }

    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
        pub difficulty: Difficulty,
    }

    impl Default for World {
        fn default() -> World {
            World::init()
        }
    }

    impl World {
        pub fn init() -> World {
            World {
                chunks: HashMap::new(),
                difficulty: Difficulty::Normal,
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
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return Block::Air;
            }
            let chunk = match self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ) {
                Some(chunk) => chunk,
                None => return Block::Air,
            };
            chunk.get_block(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
            )
        }

        pub fn set_block(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            let chunk = match self.chunks.get_mut(&(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            )) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
                id,
            );
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return 0;
            }
            let chunk = match self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ) {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_metadata(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
            )
        }

        pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            let chunk = match self.chunks.get_mut(&(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            )) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block_metadata(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
                value,
            );
        }

        pub fn chunks_exist(
            &self,
            min_x: i32,
            min_y: i32,
            min_z: i32,
            max_x: i32,
            max_y: i32,
            max_z: i32,
        ) -> bool {
            if max_y < 0 || min_y >= Chunk::HEIGHT {
                return false;
            }
            let width = Chunk::WIDTH;
            let mut chunk_x = min_x.div_euclid(width);
            while chunk_x <= max_x.div_euclid(width) {
                let mut chunk_z = min_z.div_euclid(width);
                while chunk_z <= max_z.div_euclid(width) {
                    if self.get_chunk(chunk_x, chunk_z).is_none() {
                        return false;
                    }
                    chunk_z += 1;
                }
                chunk_x += 1;
            }
            true
        }

        /// PORT-STUB: the original forwards to an optional sound sink; the
        /// shim world has none, so this is a no-op exactly as in the original
        /// when no sink is installed.
        pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}

        /// PORT-STUB: the shim has no weather, so it never rains; the original
        /// returns false before looking at the block in that case.
        pub fn can_block_be_rained_on(&self, _pos: BlockPos) -> bool {
            false
        }

        /// PORT-STUB: the original also runs redstone, leaf-decay and neighbor
        /// updates around the write; the shim world has none of those
        /// systems, so only the block and metadata write is kept.
        pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
            self.set_block(pos, id);
            self.set_block_metadata(pos, 0);
        }
    }

    pub mod testing {
        //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

        use super::{Chunk, World};
        use crate::shim::block::Block;

        pub fn flat_world(floor_height: u32) -> World {
            let mut w = World::init();
            let chunk = w.create_chunk(0, 0);
            for x in 0..(Chunk::WIDTH as u32) {
                for z in 0..(Chunk::WIDTH as u32) {
                    let mut y = 0u32;
                    while y < floor_height {
                        chunk.set_block(x, y, z, Block::Stone);
                        y += 1;
                    }
                }
            }
            w
        }
    }
}

pub mod physics {
    //! PORT-STUB: minimal stand-in for `src/game/physics.zig`. Only the
    //! functions these five entities call are ported, preserving the
    //! original order of operations (y, then x, then z).

    use rosebed_core::math::util::floor_double;
    use rosebed_core::math::Aabb;
    use rosebed_core::world::block_pos::BlockPos;

    use super::block::{self, Block, Bounds, Material};
    use super::world::{Chunk, World};

    const MAX_COLLIDING_BOXES: usize = 64;

    fn empty_box() -> Aabb {
        Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    fn offset_box(bounds: Bounds, pos: BlockPos) -> Aabb {
        let fx = pos.x as f64;
        let fy = pos.y as f64;
        let fz = pos.z as f64;
        Aabb::new(
            fx + bounds.min[0] as f64,
            fy + bounds.min[1] as f64,
            fz + bounds.min[2] as f64,
            fx + bounds.max[0] as f64,
            fy + bounds.max[1] as f64,
            fz + bounds.max[2] as f64,
        )
    }

    fn block_boxes(_world_map: &World, id: Block, pos: BlockPos, out: &mut [Aabb; 2]) -> usize {
        match id {
            Block::Cactus => out[0] = offset_box(block::CACTUS_COLLISION_BOUNDS, pos),
            Block::SoulSand => out[0] = offset_box(block::SOUL_SAND_COLLISION_BOUNDS, pos),
            Block::Fence => out[0] = offset_box(block::FENCE_COLLISION_BOUNDS, pos),
            Block::SnowLayer => out[0] = offset_box(block::SNOW_LAYER_COLLISION_BOUNDS, pos),
            _ => out[0] = offset_box(block::FULL_CUBE, pos),
        }
        1
    }

    fn colliding_boxes(
        world_map: &World,
        query: Aabb,
        out: &mut [Aabb; MAX_COLLIDING_BOXES],
    ) -> usize {
        let min_x = floor_double(query.min_x);
        let max_x = floor_double(query.max_x);
        let min_y = (floor_double(query.min_y) - 1).clamp(0, Chunk::HEIGHT - 1);
        let max_y = floor_double(query.max_y).clamp(0, Chunk::HEIGHT - 1);
        let min_z = floor_double(query.min_z);
        let max_z = floor_double(query.max_z);

        let mut count = 0usize;
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                for z in min_z..=max_z {
                    let id = world_map.get_block(BlockPos::new(x, y, z));
                    if !id.has_collision() {
                        continue;
                    }
                    let mut boxes = [empty_box(); 2];
                    let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                    for b in &boxes[..emitted] {
                        if count == MAX_COLLIDING_BOXES {
                            break;
                        }
                        out[count] = *b;
                        count += 1;
                    }
                }
            }
        }
        count
    }

    const LEDGE_STEP: f64 = 0.05;

    fn shave_toward_ledge(
        world_map: &World,
        aabb: Aabb,
        axis_dx: f64,
        axis_dz: f64,
        amount_in: f64,
    ) -> f64 {
        let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
        let mut amount = amount_in;
        while amount != 0.0 {
            let probe = aabb.offset(axis_dx * amount, -1.0, axis_dz * amount);
            if colliding_boxes(world_map, probe, &mut box_buf) != 0 {
                break;
            }
            if amount < LEDGE_STEP && amount >= -LEDGE_STEP {
                amount = 0.0;
            } else if amount > 0.0 {
                amount -= LEDGE_STEP;
            } else {
                amount += LEDGE_STEP;
            }
        }
        amount
    }

    pub fn clamp_to_ledge(world_map: &World, aabb: Aabb, dx: f64, dz: f64) -> [f64; 2] {
        [
            shave_toward_ledge(world_map, aabb, 1.0, 0.0, dx),
            shave_toward_ledge(world_map, aabb, 0.0, 1.0, dz),
        ]
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MoveResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
    }

    pub fn move_entity_among(
        world_map: &World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        obstacles: &[Aabb],
    ) -> MoveResult {
        let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
        let broad = aabb.add_coord(dx, dy, dz);
        let count = colliding_boxes(world_map, broad, &mut box_buf);
        let boxes = &box_buf[..count];

        let mut result = aabb;

        let mut moved_y = dy;
        for b in boxes {
            moved_y = b.calculate_y_offset(result, moved_y);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_y = b.calculate_y_offset(result, moved_y);
            }
        }
        result = result.offset(0.0, moved_y, 0.0);

        let mut moved_x = dx;
        for b in boxes {
            moved_x = b.calculate_x_offset(result, moved_x);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_x = b.calculate_x_offset(result, moved_x);
            }
        }
        result = result.offset(moved_x, 0.0, 0.0);

        let mut moved_z = dz;
        for b in boxes {
            moved_z = b.calculate_z_offset(result, moved_z);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_z = b.calculate_z_offset(result, moved_z);
            }
        }
        result = result.offset(0.0, 0.0, moved_z);

        MoveResult {
            aabb: result,
            dx: moved_x,
            dy: moved_y,
            dz: moved_z,
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct StepResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub y_size: f64,
    }

    const STEP_LOCK: f64 = 0.05;

    #[allow(clippy::too_many_arguments)]
    pub fn move_entity_stepping(
        world_map: &World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        step_height: f64,
        on_ground: bool,
        sneaking: bool,
        y_size: f64,
        obstacles: &[Aabb],
    ) -> StepResult {
        let plain = move_entity_among(world_map, aabb, dx, dy, dz, obstacles);
        let flat = StepResult {
            aabb: plain.aabb,
            dx: plain.dx,
            dy: plain.dy,
            dz: plain.dz,
            y_size,
        };

        let landed = on_ground || (dy != plain.dy && dy < 0.0);
        let unlocked = sneaking || y_size < STEP_LOCK;
        let obstructed = dx != plain.dx || dz != plain.dz;
        if step_height <= 0.0 || !landed || !unlocked || !obstructed {
            return flat;
        }

        let raised = move_entity_among(world_map, aabb, dx, step_height, dz, obstacles);
        let settled = move_entity_among(world_map, raised.aabb, 0.0, -step_height, 0.0, obstacles);

        if plain.dx * plain.dx + plain.dz * plain.dz
            >= raised.dx * raised.dx + raised.dz * raised.dz
        {
            return flat;
        }

        let mut stepped_y_size = y_size;
        let overhang = settled.aabb.min_y - settled.aabb.min_y.trunc();
        if overhang > 0.0 {
            stepped_y_size += overhang + 0.01;
        }

        StepResult {
            aabb: settled.aabb,
            dx: raised.dx,
            dy: settled.dy,
            dz: raised.dz,
            y_size: stepped_y_size,
        }
    }

    pub fn ground_friction(
        world_map: &World,
        box_: Aabb,
        x: f64,
        z: f64,
        air_friction: f32,
    ) -> f32 {
        let below = world_map.get_block(BlockPos::new(
            floor_double(x),
            floor_double(box_.min_y) - 1,
            floor_double(z),
        ));
        let slipperiness = if below == Block::Air {
            block::DEFAULT_SLIPPERINESS
        } else {
            below.slipperiness()
        };
        slipperiness * air_friction
    }

    pub const COLLIDED_INSET: f64 = 0.001;

    pub struct TouchedCells {
        pub min: [i32; 3],
        pub max: [i32; 3],
        pub cursor: [i32; 3],
        pub exhausted: bool,
    }

    impl TouchedCells {
        pub fn next(&mut self) -> Option<[i32; 3]> {
            if self.exhausted {
                return None;
            }
            let cell = self.cursor;
            self.cursor[2] += 1;
            if self.cursor[2] > self.max[2] {
                self.cursor[2] = self.min[2];
                self.cursor[1] += 1;
                if self.cursor[1] > self.max[1] {
                    self.cursor[1] = self.min[1];
                    self.cursor[0] += 1;
                    if self.cursor[0] > self.max[0] {
                        self.exhausted = true;
                    }
                }
            }
            Some(cell)
        }
    }

    pub fn touched_cells(box_: Aabb) -> TouchedCells {
        let min: [i32; 3] = [
            floor_double(box_.min_x + COLLIDED_INSET),
            floor_double(box_.min_y + COLLIDED_INSET),
            floor_double(box_.min_z + COLLIDED_INSET),
        ];
        let max: [i32; 3] = [
            floor_double(box_.max_x - COLLIDED_INSET),
            floor_double(box_.max_y - COLLIDED_INSET),
            floor_double(box_.max_z - COLLIDED_INSET),
        ];
        TouchedCells {
            min,
            max,
            cursor: min,
            exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
        }
    }

    pub fn count_touched_blocks(world_map: &World, box_: Aabb, id: Block) -> u32 {
        let mut cells = touched_cells(box_);
        if !world_map.chunks_exist(
            cells.min[0],
            cells.min[1],
            cells.min[2],
            cells.max[0],
            cells.max[1],
            cells.max[2],
        ) {
            return 0;
        }

        let mut count = 0u32;
        while let Some(cell) = cells.next() {
            if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
                count += 1;
            }
        }
        count
    }

    pub fn touches_block(world_map: &World, box_: Aabb, id: Block) -> bool {
        count_touched_blocks(world_map, box_, id) > 0
    }

    pub fn is_bounding_box_burning(world_map: &World, box_: Aabb) -> bool {
        let mut cells = touched_cells(box_);
        if !world_map.chunks_exist(
            cells.min[0],
            cells.min[1],
            cells.min[2],
            cells.max[0],
            cells.max[1],
            cells.max[2],
        ) {
            return false;
        }

        while let Some(cell) = cells.next() {
            match world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) {
                Block::Fire | Block::FlowingLava | Block::StationaryLava => return true,
                _ => {}
            }
        }
        false
    }

    pub fn is_in_lava(world_map: &World, box_: Aabb) -> bool {
        let query = box_.expand(-0.1, -0.4, -0.1);
        let min_x = floor_double(query.min_x);
        let min_y = floor_double(query.min_y);
        let min_z = floor_double(query.min_z);
        let max_x = floor_double(query.max_x + 1.0);
        let max_y = floor_double(query.max_y + 1.0);
        let max_z = floor_double(query.max_z + 1.0);

        for x in min_x..max_x {
            for y in min_y..max_y {
                for z in min_z..max_z {
                    if world_map.get_block(BlockPos::new(x, y, z)).material() == Material::Lava {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn is_box_obstructed(world_map: &World, box_: Aabb) -> bool {
        let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
        let count = colliding_boxes(world_map, box_, &mut box_buf);
        for candidate in &box_buf[..count] {
            if candidate.intersects(box_) {
                return true;
            }
        }
        false
    }
}

pub mod entity {
    //! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.
    //!
    //! The full struct also carries `remote: ?Remote`; none of the five
    //! entities here touch it, so it is left out.

    use rosebed_core::math::util::floor_double;
    use rosebed_core::math::{Aabb, Vec3};
    use rosebed_core::world::block_pos::BlockPos;

    use super::block::Block;
    use super::physics;
    use super::world::World;

    pub type Id = u32;
    pub const NO_ID: Id = 0;

    #[derive(Clone, Debug)]
    pub struct Entity {
        pub id: Id,
        pub position: Vec3,
        pub prev_position: Vec3,
        pub motion: Vec3,
        pub on_ground: bool,
        pub blocked_horizontally: bool,
        pub in_water: bool,
        pub in_web: bool,
        pub sneaking: bool,
        pub triggers_walking: bool,
        pub distance_walked: f32,
        pub prev_distance_walked: f32,
        pub next_step_distance: i32,
        pub stepped_on: Option<[i32; 3]>,
        pub width: f64,
        pub height: f64,
        pub step_height: f64,
        pub y_size: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Moved {
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub blocked_x: bool,
        pub blocked_y: bool,
        pub blocked_z: bool,
    }

    pub const CAUGHT_FIRE_TICKS: i32 = 300;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FireContact {
        None,
        Sizzled,
    }

    impl Entity {
        pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
            Entity {
                id: NO_ID,
                position,
                prev_position: position,
                motion: Vec3::ZERO,
                on_ground: false,
                blocked_horizontally: false,
                in_water: false,
                in_web: false,
                sneaking: false,
                triggers_walking: true,
                distance_walked: 0.0,
                prev_distance_walked: 0.0,
                next_step_distance: 1,
                stepped_on: None,
                width,
                height,
                step_height: 0.0,
                y_size: 0.0,
            }
        }

        pub fn bounding_box(&self) -> Aabb {
            let half = self.width / 2.0;
            Aabb::new(
                self.position.x - half,
                self.position.y,
                self.position.z - half,
                self.position.x + half,
                self.position.y + self.height,
                self.position.z + half,
            )
        }

        pub fn begin_tick(&mut self) {
            self.prev_position = self.position;
        }

        pub fn step_fire_contact(
            fire: &mut i32,
            resistance: i32,
            burning: bool,
            wet: bool,
        ) -> FireContact {
            if burning {
                if !wet {
                    *fire += 1;
                    if *fire == 0 {
                        *fire = CAUGHT_FIRE_TICKS;
                    }
                }
            } else if *fire <= 0 {
                *fire = -resistance;
            }

            if wet && *fire > 0 {
                *fire = -resistance;
                return FireContact::Sizzled;
            }
            FireContact::None
        }

        /// `move` is a Rust keyword, so the original name is kept with a raw
        /// identifier (`r#move`).
        pub fn r#move(&mut self, world_map: &World) -> Moved {
            self.move_among(world_map, &[])
        }

        pub fn move_among(&mut self, world_map: &World, obstacles: &[Aabb]) -> Moved {
            let before_x = self.position.x;
            let before_z = self.position.z;
            let mut dx = self.motion.x;
            let mut dy = self.motion.y;
            let mut dz = self.motion.z;
            if self.in_web {
                self.in_web = false;
                dx *= super::block::WEB_DRAG;
                dy *= super::block::WEB_VERTICAL_DRAG;
                dz *= super::block::WEB_DRAG;
                self.motion = Vec3::ZERO;
            }

            let sneak_stepping = self.sneaking && self.on_ground;
            if sneak_stepping {
                let clamped =
                    physics::clamp_to_ledge(world_map, self.bounding_box(), dx, dz);
                dx = clamped[0];
                dz = clamped[1];
            }

            self.y_size *= 0.4;
            let result = physics::move_entity_stepping(
                world_map,
                self.bounding_box(),
                dx,
                dy,
                dz,
                self.step_height,
                self.on_ground,
                sneak_stepping,
                self.y_size,
                obstacles,
            );
            self.y_size = result.y_size;

            self.position = Vec3::new(
                (result.aabb.min_x + result.aabb.max_x) / 2.0,
                result.aabb.min_y,
                (result.aabb.min_z + result.aabb.max_z) / 2.0,
            );

            let moved = Moved {
                dx: result.dx,
                dy: result.dy,
                dz: result.dz,
                blocked_x: dx != result.dx,
                blocked_y: dy != result.dy,
                blocked_z: dz != result.dz,
            };

            self.on_ground = moved.blocked_y && dy < 0.0;
            self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
            if moved.blocked_x {
                self.motion.x = 0.0;
            }
            if moved.blocked_y {
                self.motion.y = 0.0;
            }
            if moved.blocked_z {
                self.motion.z = 0.0;
            }

            if self.triggers_walking && !sneak_stepping {
                let walked_x = self.position.x - before_x;
                let walked_z = self.position.z - before_z;
                self.track_walking(world_map, walked_x, walked_z);
            }

            if physics::touches_block(world_map, self.bounding_box(), Block::Web) {
                self.in_web = true;
            }

            let mut soul_sand =
                physics::count_touched_blocks(world_map, self.bounding_box(), Block::SoulSand);
            while soul_sand > 0 {
                self.motion.x *= super::block::SOUL_SAND_DRAG;
                self.motion.z *= super::block::SOUL_SAND_DRAG;
                soul_sand -= 1;
            }

            moved
        }

        fn track_walking(&mut self, world_map: &World, dx: f64, dz: f64) {
            self.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

            let x = floor_double(self.position.x);
            let y = floor_double(self.position.y - 0.2);
            let z = floor_double(self.position.z);
            let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == Block::Fence {
                Block::Fence
            } else {
                world_map.get_block(BlockPos::new(x, y, z))
            };
            if self.distance_walked <= self.next_step_distance as f32 || under == Block::Air {
                return;
            }

            self.next_step_distance += 1;
            self.stepped_on = Some([x, y, z]);

            let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == Block::SnowLayer;
            if !covered && under.material().is_liquid() {
                return;
            }
            // PORT-STUB: the step sound would be forwarded to
            // `World.playSoundEffect`, which has no sink in the shim world.
        }

        pub fn render_position(&self, partial_ticks: f32) -> Vec3 {
            self.prev_position.lerp(self.position, partial_ticks as f64)
        }
    }
}

pub mod block_update {
    //! PORT-STUB: minimal stand-in for `src/world/block_update.zig`.

    use rosebed_core::world::block_pos::BlockPos;

    use super::block::Block;
    use super::world::World;

    /// PORT-STUB: only the `fire` path is needed here. In the original
    /// `canPlaceAt` sends `fire` to `canStayAt`, whose `else` arm is `true`,
    /// so placement is never refused for fire.
    pub fn can_place_at(_world_map: &World, _pos: BlockPos, _id: Block) -> bool {
        true
    }
}
