//! Rust port of rosebed's projectile entities: `src/game/entity/Arrow.zig`,
//! `Fireball.zig`, `Thrown.zig` and `projectile.zig`.
//!
//! Port adaptations, following the conventions of the other Rust crates:
//! - Zig's `anytype` receivers in `projectile.zig` become the
//!   [`projectile::ProjectileBody`] trait, which exposes exactly the fields
//!   those helpers touch (`base`, `yaw`, `pitch`, `prev_yaw`, `prev_pitch`).
//! - Read-only by-value parameters (`player: Player`, `arrow: Arrow`) become
//!   references; `*T` receivers become `&mut T`.
//! - Zig's `u4` block metadata is carried in a `u8` masked to four bits.
//!
//! The dependencies of these modules that are not ported to this crate yet
//! are stood in for locally in [`shim`], each marked `// PORT-STUB:` with the
//! Zig source it was extracted from.

pub mod arrow;
pub mod fireball;
pub mod projectile;
pub mod thrown;

/// PORT-STUB shims for dependencies that are not part of this crate.
///
/// Only the pieces the four ported modules reach are covered; the full ports
/// live in their own crates (or are being ported in parallel).
pub mod shim {
    pub mod block {
        //! PORT-STUB: minimal stand-in for the parts of `src/world/block.zig`
        //! reached by the ported modules: `Block`, `Material`, `Bounds`,
        //! `Side` and their helper functions.

        /// Only the variants the ported modules can reach, with their real
        /// ids.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Block {
            #[default]
            Air = 0,
            Stone = 1,
            FlowingWater = 8,
            StationaryWater = 9,
            TallGrass = 31,
            Fire = 51,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Material {
            Air,
            Fire,
            Rock,
            Water,
            Plants,
        }

        impl Material {
            pub fn blocks_grass(self) -> bool {
                !matches!(self, Material::Air | Material::Fire | Material::Plants)
            }

            pub fn is_liquid(self) -> bool {
                matches!(self, Material::Water)
            }

            pub fn is_solid(self) -> bool {
                self.blocks_grass() && !self.is_liquid()
            }
        }

        /// `world.Side` from `src/world/block.zig`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Side {
            Down,
            Up,
            North,
            South,
            West,
            East,
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Bounds {
            pub min: [f32; 3],
            pub max: [f32; 3],
        }

        fn plant_bounds(half_width: f32, height: f32) -> Bounds {
            Bounds {
                min: [0.5 - half_width, 0.0, 0.5 - half_width],
                max: [0.5 + half_width, height, 0.5 + half_width],
            }
        }

        pub const FULL_CUBE: Bounds = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };

        impl Block {
            pub fn from_backing_int(value: u8) -> Block {
                // PORT-STUB: the shim carries only the variants the ported
                // modules reach; any other block id collapses to air.
                match value {
                    0 => Block::Air,
                    1 => Block::Stone,
                    8 => Block::FlowingWater,
                    9 => Block::StationaryWater,
                    31 => Block::TallGrass,
                    51 => Block::Fire,
                    _ => Block::Air,
                }
            }

            pub fn material(self) -> Material {
                match self {
                    Block::Air => Material::Air,
                    Block::Stone => Material::Rock,
                    Block::FlowingWater | Block::StationaryWater => Material::Water,
                    Block::TallGrass => Material::Plants,
                    Block::Fire => Material::Fire,
                }
            }

            pub fn is_liquid(self) -> bool {
                self.material().is_liquid()
            }

            pub fn is_solid(self) -> bool {
                self.material().is_solid()
            }

            pub fn has_collision(self) -> bool {
                // PORT-STUB: the original also excludes `plate` shapes, `web`
                // and signs; none of those are in the shim's variant set.
                self.is_solid()
            }

            pub fn selection_bounds(self, _metadata: u8) -> Bounds {
                match self {
                    Block::TallGrass => plant_bounds(0.4, 0.8),
                    _ => FULL_CUBE,
                }
            }
        }
    }

    pub mod entity {
        //! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.

        use rosebed_core::math::util::floor_double;
        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::block_pos::BlockPos;

        use crate::shim::block::Material;
        use crate::shim::world::World;

        pub type Id = u32;
        pub const NO_ID: Id = 0;

        #[derive(Clone, Debug)]
        pub struct Entity {
            pub id: Id,
            pub position: Vec3,
            pub prev_position: Vec3,
            pub motion: Vec3,
            pub on_ground: bool,
            pub in_water: bool,
            pub width: f64,
            pub height: f64,
            pub y_size: f64,
        }

        impl Entity {
            pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
                Entity {
                    id: NO_ID,
                    position,
                    prev_position: position,
                    motion: Vec3::ZERO,
                    on_ground: false,
                    in_water: false,
                    width,
                    height,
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

            pub fn update_water_state(&mut self, world_map: &World) {
                match handle_water_movement(world_map, self.bounding_box().expand(0.0, -0.4, 0.0)) {
                    None => self.in_water = false,
                    Some(push) => {
                        self.motion = self.motion.add(push);
                        self.in_water = true;
                    }
                }
            }
        }

        const FLOW_ACCELERATION: f64 = 0.014;

        fn fluid_percent_air(meta: u8) -> f32 {
            // PORT-STUB: `src/world/fluid.zig` percentAir.
            let level: u8 = if meta >= 8 { 0 } else { meta };
            (level as u32 + 1) as f32 / 9.0
        }

        fn fluid_surface(world_map: &World, pos: BlockPos) -> f64 {
            // PORT-STUB: `src/game/physics.zig` fluidSurface.
            (pos.y + 1) as f64 - fluid_percent_air(world_map.get_block_metadata(pos)) as f64
        }

        fn handle_water_movement(world_map: &World, bounding_box: Aabb) -> Option<Vec3> {
            // PORT-STUB: `src/game/physics.zig` handleWaterMovement.
            // `world.fluid.flowVector` is not ported; still water carries no
            // flow, so the summed flow stays zero and the push is zero.
            let query = bounding_box.contract(0.001, 0.001, 0.001);
            let min_x = floor_double(query.min_x);
            let max_x = floor_double(query.max_x + 1.0);
            let min_y = floor_double(query.min_y);
            let max_y = floor_double(query.max_y + 1.0);
            let min_z = floor_double(query.min_z);
            let max_z = floor_double(query.max_z + 1.0);

            if !world_map.chunks_exist(min_x, min_y, min_z, max_x, max_y, max_z) {
                return None;
            }

            let mut touching = false;
            let flow = Vec3::ZERO;

            for x in min_x..max_x {
                for y in min_y..max_y {
                    for z in min_z..max_z {
                        let pos = BlockPos::new(x, y, z);
                        if world_map.get_block(pos).material() != Material::Water {
                            continue;
                        }
                        if (max_y as f64) < fluid_surface(world_map, pos) {
                            continue;
                        }
                        touching = true;
                    }
                }
            }

            if !touching {
                return None;
            }
            if flow.length() <= 0.0 {
                return Some(Vec3::ZERO);
            }
            Some(flow.normalize().scale(FLOW_ACCELERATION))
        }
    }

    pub mod item {
        //! PORT-STUB: minimal stand-in for `src/world/item.zig`.

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u16)]
        pub enum Item {
            Snowball = 332,
            Egg = 344,
        }
    }

    pub mod entity_nbt {
        //! PORT-STUB: minimal stand-in for `src/world/entity_nbt.zig`.

        use rosebed_core::math::Vec3;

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

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Arrow {
            pub base: Base,
            pub tile: [i16; 3],
            pub in_tile: u8,
            pub in_data: u8,
            pub shake: u8,
            pub in_ground: bool,
            pub from_player: bool,
        }
    }

    pub mod player {
        //! PORT-STUB: minimal stand-in for `src/game/Player.zig`.

        use rosebed_core::math::Vec3;

        use crate::shim::entity::Entity;

        pub const WIDTH: f64 = 0.6;
        pub const HEIGHT: f64 = 1.8;
        pub const EYE_HEIGHT: f64 = 1.62;

        #[derive(Clone, Debug)]
        pub struct Player {
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub y_size: f64,
        }

        impl Player {
            pub fn spawn(position: Vec3) -> Player {
                Player {
                    base: Entity::init(position, WIDTH, HEIGHT),
                    yaw: 0.0,
                    pitch: 0.0,
                    y_size: 0.0,
                }
            }

            pub fn eye_position(&self) -> Vec3 {
                Vec3::new(
                    self.base.position.x,
                    self.base.position.y + EYE_HEIGHT - self.y_size,
                    self.base.position.z,
                )
            }
        }
    }

    pub mod world {
        //! PORT-STUB: minimal stand-in for `src/world/World.zig` and
        //! `src/world/Chunk.zig`.

        use std::collections::HashMap;

        use rosebed_core::world::block_pos::BlockPos;

        use crate::shim::block::Block;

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
        }

        impl World {
            pub fn init() -> World {
                World {
                    chunks: HashMap::new(),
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
        }

        pub mod testing {
            //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

            use super::{Chunk, World};
            use crate::shim::block::Block;

            pub fn flat_world(floor_height: u32) -> World {
                let mut w = World::init();
                let chunk = w.create_chunk(0, 0);
                for x in 0..Chunk::WIDTH as u32 {
                    for z in 0..Chunk::WIDTH as u32 {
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

    pub mod raycast {
        //! PORT-STUB: minimal stand-in for `src/game/raycast.zig`.
        //!
        //! `castCollision` and `castBlocks` are ported whole (they are what
        //! `Arrow.zig`, `Fireball.zig` and `Thrown.zig` call); the
        //! targeting-only `cast`/`castWith` entry points are not.

        use rosebed_core::math::Vec3;
        use rosebed_core::math::util::floor_double;
        use rosebed_core::world::block_pos::BlockPos;

        use crate::shim::block::{Bounds, Side};
        use crate::shim::world::World;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Hit {
            pub pos: BlockPos,
            pub face: Side,
            pub distance: f64,
        }

        struct BoundsHit {
            face: Side,
            distance: f64,
        }

        const MAX_STEPS: u32 = 200;

        const LOW_FACES: [Side; 3] = [Side::West, Side::Down, Side::North];
        const HIGH_FACES: [Side; 3] = [Side::East, Side::Up, Side::South];

        fn bounds_hit(
            bounds: Bounds,
            cell: [i32; 3],
            origin: [f64; 3],
            direction: [f64; 3],
            max_distance: f64,
        ) -> Option<BoundsHit> {
            let mut entry: f64 = 0.0;
            let mut exit = max_distance;
            let mut entry_face = Side::Down;
            let mut exit_face = Side::Down;
            let mut entered = false;

            for axis in 0..3 {
                let base = cell[axis] as f64;
                let low = base + bounds.min[axis] as f64;
                let high = base + bounds.max[axis] as f64;

                if direction[axis] == 0.0 {
                    if origin[axis] < low || origin[axis] > high {
                        return None;
                    }
                    continue;
                }

                let to_low = (low - origin[axis]) / direction[axis];
                let to_high = (high - origin[axis]) / direction[axis];
                let near = to_low.min(to_high);
                let far = to_low.max(to_high);

                if near > entry {
                    entry = near;
                    entry_face = if to_low < to_high {
                        LOW_FACES[axis]
                    } else {
                        HIGH_FACES[axis]
                    };
                    entered = true;
                }
                if far < exit {
                    exit = far;
                    exit_face = if to_low < to_high {
                        HIGH_FACES[axis]
                    } else {
                        LOW_FACES[axis]
                    };
                }
            }

            if entry > exit {
                return None;
            }
            Some(BoundsHit {
                face: if entered { entry_face } else { exit_face },
                distance: entry,
            })
        }

        #[derive(Clone, Copy)]
        enum StopRule {
            Targeting(bool),
            Collision,
        }

        fn stops_ray(id: crate::shim::block::Block, metadata: u8, hit_liquids: bool) -> bool {
            use crate::shim::block::Block;
            if id == Block::Air || id == Block::Fire {
                return false;
            }
            if id.is_liquid() {
                return hit_liquids && metadata == 0;
            }
            true
        }

        fn stops(rule: StopRule, id: crate::shim::block::Block, metadata: u8) -> bool {
            match rule {
                StopRule::Targeting(hit_liquids) => stops_ray(id, metadata, hit_liquids),
                StopRule::Collision => id.has_collision(),
            }
        }

        pub fn cast_collision(
            world_map: &World,
            origin: Vec3,
            direction: Vec3,
            max_distance: f64,
        ) -> Option<Hit> {
            cast_stopping(
                world_map,
                origin,
                direction,
                max_distance,
                StopRule::Collision,
            )
        }

        pub fn cast_blocks(
            world_map: &World,
            origin: Vec3,
            direction: Vec3,
            max_distance: f64,
        ) -> Option<Hit> {
            cast_stopping(
                world_map,
                origin,
                direction,
                max_distance,
                StopRule::Targeting(false),
            )
        }

        fn cast_stopping(
            world_map: &World,
            origin: Vec3,
            direction: Vec3,
            max_distance: f64,
            rule: StopRule,
        ) -> Option<Hit> {
            let start = [origin.x, origin.y, origin.z];
            let along = [direction.x, direction.y, direction.z];

            let mut cell = [
                floor_double(start[0]),
                floor_double(start[1]),
                floor_double(start[2]),
            ];

            for _ in 0..MAX_STEPS {
                let pos = BlockPos::new(cell[0], cell[1], cell[2]);
                let id = world_map.get_block(pos);
                let metadata = world_map.get_block_metadata(pos);
                if stops(rule, id, metadata) {
                    if let Some(hit) = bounds_hit(
                        id.selection_bounds(metadata),
                        cell,
                        start,
                        along,
                        max_distance,
                    ) {
                        return Some(Hit {
                            pos,
                            face: hit.face,
                            distance: hit.distance,
                        });
                    }
                }

                let mut crossed: f64 = f64::INFINITY;
                let mut axis: usize = 3;
                for candidate in 0..3 {
                    if along[candidate] == 0.0 {
                        continue;
                    }
                    let boundary =
                        (cell[candidate] + if along[candidate] > 0.0 { 1 } else { 0 }) as f64;
                    let distance = (boundary - start[candidate]) / along[candidate];
                    if distance < crossed {
                        crossed = distance;
                        axis = candidate;
                    }
                }

                if axis == 3 || crossed > max_distance {
                    return None;
                }
                cell[axis] += if along[axis] > 0.0 { 1 } else { -1 };
            }

            None
        }
    }
}
