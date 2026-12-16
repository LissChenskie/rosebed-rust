//! Port of `src/game/entity/Monster.zig`.
//!
//! The shared AI of every hostile mob: picking a player to chase, checking
//! line of sight, the melee strike with its cooldown, and the dark/dry spawn
//! gate.
//!
//! Modules this port depends on but that are not ported in this crate yet are
//! represented by the smallest local shims below. Every shim is marked
//! `PORT-STUB:` and keeps the name and signature of the Zig declaration it
//! stands in for; behavior is implemented only as far as the monster code and
//! its carried-over tests exercise it.

use rosebed_core::math::util;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::JavaRandom;

// ---------------------------------------------------------------------------
// PORT-STUB: `src/game/Entity.zig` (the parts Monster.zig touches).
// ---------------------------------------------------------------------------

// PORT-STUB: `Entity.Id`.
pub type EntityId = u32;

// PORT-STUB: `Entity.no_id`.
pub const NO_ID: EntityId = 0;

// PORT-STUB: `Entity`, reduced to the fields and helpers Monster.zig reads.
#[derive(Clone, Debug)]
pub struct Entity {
    pub id: EntityId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub width: f64,
    pub height: f64,
}

impl Entity {
    // PORT-STUB: `Entity.init`.
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            width,
            height,
        }
    }

    // PORT-STUB: `Entity.boundingBox`.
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

    // PORT-STUB: `Entity.lightSamplePosition`.
    pub fn light_sample_position(&self) -> [i32; 3] {
        [
            util::floor_double(self.position.x),
            util::floor_double(self.position.y + self.height * 0.66),
            util::floor_double(self.position.z),
        ]
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/world/block.zig` (the parts the monster code touches).
// ---------------------------------------------------------------------------

// PORT-STUB: `block.Bounds`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

// PORT-STUB: `Block`, reduced to the ids the monster tests put in a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Stone,
}

impl Block {
    // PORT-STUB: `Block.hasCollision`.
    pub fn has_collision(self) -> bool {
        match self {
            Block::Air => false,
            Block::Stone => true,
        }
    }

    // PORT-STUB: `Block.isLiquid`.
    pub fn is_liquid(self) -> bool {
        match self {
            Block::Air | Block::Stone => false,
        }
    }

    // PORT-STUB: `Block.selectionBounds`; only the full-cube shape is modelled.
    pub fn selection_bounds(self, _metadata: u8) -> Bounds {
        Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        }
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/world/NibbleArray.zig`, `src/world/Chunk.zig` and
// `src/world/World.zig` (the parts the monster code touches).
// ---------------------------------------------------------------------------

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 128;
const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

// PORT-STUB: `NibbleArray`, a packed four-bit array.
#[derive(Clone)]
struct NibbleArray {
    data: Vec<u8>,
}

impl NibbleArray {
    fn new() -> NibbleArray {
        NibbleArray {
            data: vec![0; CHUNK_VOLUME / 2],
        }
    }

    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x as usize) << 11) | ((z as usize) << 7) | y as usize
    }

    fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0x0F } else { byte >> 4 }
    }

    fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = Self::index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | (value & 0x0F);
        } else {
            self.data[b] = (self.data[b] & 0x0F) | ((value & 0x0F) << 4);
        }
    }
}

// PORT-STUB: `Chunk`, reduced to block, metadata and light storage.
#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
    metadata: NibbleArray,
    sky_light: NibbleArray,
    block_light: NibbleArray,
}

impl Chunk {
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; CHUNK_VOLUME],
            metadata: NibbleArray::new(),
            sky_light: NibbleArray::new(),
            block_light: NibbleArray::new(),
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x as usize) << 11) | ((z as usize) << 7) | y as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata.set(x, y, z, value);
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light.get(x, y, z)
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light.set(x, y, z, value);
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light.get(x, y, z)
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light.set(x, y, z, value);
    }
}

// PORT-STUB: `World.Difficulty`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    // PORT-STUB: `Difficulty.scaleHostileDamage`.
    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => amount / 3 + 1,
            Difficulty::Normal => amount,
            Difficulty::Hard => amount * 3 / 2,
        }
    }
}

// PORT-STUB: `World`, reduced to chunk access, light storage and the
// difficulty fields Monster.zig reads.
#[derive(Clone)]
pub struct World {
    pub chunks: std::collections::HashMap<(i32, i32), Chunk>,
    pub difficulty: Difficulty,
    pub pvp: bool,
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
            chunks: std::collections::HashMap::new(),
            difficulty: Difficulty::Normal,
            pvp: true,
            skylight_subtracted: 0,
            brightness: light::brightness_table(0.05),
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
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return Block::Air;
        }
        let Some(chunk) = self.get_chunk(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return Block::Air;
        };
        chunk.get_block(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= CHUNK_HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.get_chunk(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            pos.x.div_euclid(CHUNK_WIDTH as i32),
            pos.z.div_euclid(CHUNK_WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(
            pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
        )
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/world/light.zig` (the queries Monster.zig uses).
// ---------------------------------------------------------------------------

pub mod light {
    use super::*;

    pub const MAX_LEVEL: u8 = 15;

    // PORT-STUB: `light.brightnessTable`.
    pub fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        for (level, entry) in table.iter_mut().enumerate() {
            let darkness = 1.0 - level as f32 / 15.0;
            *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        }
        table
    }

    fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map.get_sky_light(pos).saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    fn borrows_neighbor_light(id: Block) -> bool {
        // PORT-STUB: only air and stone exist in this shim, and neither
        // borrows light (the real check covers slab and stairs).
        match id {
            Block::Air | Block::Stone => false,
        }
    }

    // PORT-STUB: `light.levelAt`.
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

    // PORT-STUB: `light.brightnessAt`.
    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/game/physics.zig` (the queries Monster.zig uses).
// ---------------------------------------------------------------------------

pub mod physics {
    use super::*;

    pub const MAX_COLLIDING_BOXES: usize = 64;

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

    fn block_boxes(world_map: &World, id: Block, pos: BlockPos, out: &mut [Aabb; 2]) -> usize {
        // PORT-STUB: the per-shape special cases (door, stairs, cactus, ...)
        // are not modelled; every colliding block uses its selection bounds.
        out[0] = offset_box(id.selection_bounds(world_map.get_block_metadata(pos)), pos);
        1
    }

    fn colliding_boxes(world_map: &World, query: Aabb, out: &mut [Aabb; MAX_COLLIDING_BOXES]) -> usize {
        let min_x = util::floor_double(query.min_x);
        let max_x = util::floor_double(query.max_x);
        let min_y = (util::floor_double(query.min_y) - 1).clamp(0, CHUNK_HEIGHT as i32 - 1);
        let max_y = util::floor_double(query.max_y).clamp(0, CHUNK_HEIGHT as i32 - 1);
        let min_z = util::floor_double(query.min_z);
        let max_z = util::floor_double(query.max_z);

        let mut count = 0usize;
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                for z in min_z..=max_z {
                    let id = world_map.get_block(BlockPos::new(x, y, z));
                    if !id.has_collision() {
                        continue;
                    }
                    let mut boxes = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); 2];
                    let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                    for candidate in &boxes[..emitted] {
                        if count == MAX_COLLIDING_BOXES {
                            break;
                        }
                        out[count] = *candidate;
                        count += 1;
                    }
                }
            }
        }
        count
    }

    // PORT-STUB: `physics.isBoxObstructed`.
    pub fn is_box_obstructed(world_map: &World, bbox: Aabb) -> bool {
        let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); MAX_COLLIDING_BOXES];
        let count = colliding_boxes(world_map, bbox, &mut box_buf);
        box_buf[..count]
            .iter()
            .any(|candidate| candidate.intersects(bbox))
    }

    // PORT-STUB: `physics.isAnyLiquid`.
    pub fn is_any_liquid(world_map: &World, bbox: Aabb) -> bool {
        let mut min_x = util::floor_double(bbox.min_x);
        let mut min_y = util::floor_double(bbox.min_y);
        let mut min_z = util::floor_double(bbox.min_z);
        let max_x = util::floor_double(bbox.max_x + 1.0);
        let max_y = util::floor_double(bbox.max_y + 1.0);
        let max_z = util::floor_double(bbox.max_z + 1.0);

        if bbox.min_x < 0.0 {
            min_x -= 1;
        }
        if bbox.min_y < 0.0 {
            min_y -= 1;
        }
        if bbox.min_z < 0.0 {
            min_z -= 1;
        }

        for x in min_x..max_x {
            for y in min_y..max_y {
                for z in min_z..max_z {
                    if world_map.get_block(BlockPos::new(x, y, z)).is_liquid() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/game/raycast.zig` (the collision ray Monster.canSee casts).
// ---------------------------------------------------------------------------

pub mod raycast {
    use super::*;

    // PORT-STUB: `world.Side`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Side {
        West,
        East,
        Down,
        Up,
        North,
        South,
    }

    const LOW_FACES: [Side; 3] = [Side::West, Side::Down, Side::North];
    const HIGH_FACES: [Side; 3] = [Side::East, Side::Up, Side::South];

    // PORT-STUB: `raycast.Hit`.
    #[derive(Clone, Copy, Debug)]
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
                entry_face = if to_low < to_high { LOW_FACES[axis] } else { HIGH_FACES[axis] };
                entered = true;
            }
            if far < exit {
                exit = far;
                exit_face = if to_low < to_high { HIGH_FACES[axis] } else { LOW_FACES[axis] };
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

    // PORT-STUB: `raycast.castCollision`.
    pub fn cast_collision(
        world_map: &World,
        origin: Vec3,
        direction: Vec3,
        max_distance: f64,
    ) -> Option<Hit> {
        let start = [origin.x, origin.y, origin.z];
        let along = [direction.x, direction.y, direction.z];

        let mut cell = [
            util::floor_double(start[0]),
            util::floor_double(start[1]),
            util::floor_double(start[2]),
        ];

        for _ in 0..MAX_STEPS {
            let pos = BlockPos::new(cell[0], cell[1], cell[2]);
            let id = world_map.get_block(pos);
            let metadata = world_map.get_block_metadata(pos);
            // The `collision` stop rule: only blocks with a collision shape
            // stop the ray.
            if id.has_collision()
                && let Some(hit) =
                    bounds_hit(id.selection_bounds(metadata), cell, start, along, max_distance)
            {
                return Some(Hit {
                    pos,
                    face: hit.face,
                    distance: hit.distance,
                });
            }

            let mut crossed: f64 = f64::INFINITY;
            let mut axis: usize = 3;
            for (candidate, component) in along.iter().enumerate() {
                if *component == 0.0 {
                    continue;
                }
                let boundary: f64 = (cell[candidate]
                    + if *component > 0.0 { 1 } else { 0 }) as f64;
                let distance = (boundary - start[candidate]) / component;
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

// ---------------------------------------------------------------------------
// PORT-STUB: `src/world/pathfinder.zig` (path storage only), and
// `src/game/entity/Animal.zig` (the parts Monster.zig touches).
// ---------------------------------------------------------------------------

// PORT-STUB: the pathfinder's `anyerror` in Zig.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PathError;

// PORT-STUB: `pathfinder.Mob`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PathMob {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub width: f32,
    pub height: f32,
}

impl PathMob {
    fn footprint_offset(&self) -> f64 {
        // `@intFromFloat(width + 1.0)` truncates toward zero.
        ((self.width + 1.0) as i32) as f64 * 0.5
    }
}

// PORT-STUB: `pathfinder.Path`, the stored waypoints and cursor.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub points: Vec<BlockPos>,
    pub index: usize,
}

impl Path {
    pub fn increment_index(&mut self) {
        self.index += 1;
    }

    pub fn is_finished(&self) -> bool {
        self.index >= self.points.len()
    }

    pub fn destination(&self) -> Option<BlockPos> {
        self.points.last().copied()
    }

    pub fn position(&self, mob: PathMob) -> Vec3 {
        let offset = mob.footprint_offset();
        let point = self.points[self.index];
        Vec3::new(point.x as f64 + offset, point.y as f64, point.z as f64 + offset)
    }
}

// PORT-STUB: `Animal`, reduced to the fields Monster.zig reads and the
// helpers it calls.
#[derive(Clone, Debug)]
pub struct Animal {
    pub base: Entity,
    pub path: Option<Path>,
    pub path_weight: fn(&World, BlockPos) -> f32,
    pub entity_age: i32,
    pub pitch: f32,
}

// PORT-STUB: `Animal.Spec`, reduced to the dimensions the monster tests pass.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
}

// PORT-STUB: `Animal.Chase`.
#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub position: Vec3,
    pub eye_height: f64,
    pub ceased: bool,
}

impl Animal {
    pub const CHASE_PATH_RANGE: f32 = 16.0;

    // PORT-STUB: `Animal.eye_height_fraction`.
    pub const EYE_HEIGHT_FRACTION: f64 = 0.85;

    // PORT-STUB: `Animal.spawn`, reduced to the base entity and AI fields.
    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        Animal {
            base: Entity::init(position, spec.width, spec.height),
            path: None,
            path_weight: default_path_weight,
            entity_age: 0,
            pitch: 0.0,
        }
    }

    // PORT-STUB: `Animal.eyeHeight`.
    pub fn eye_height(&self) -> f64 {
        self.base.height * Self::EYE_HEIGHT_FRACTION
    }

    // PORT-STUB: `Animal.distanceSquaredTo`.
    pub fn distance_squared_to(&self, position: Vec3) -> f64 {
        self.base.position.distance_squared_to(position)
    }

    // PORT-STUB: `Animal.pathMob`.
    pub fn path_mob(&self) -> PathMob {
        let bbox = self.base.bounding_box();
        PathMob {
            min_x: bbox.min_x,
            min_y: bbox.min_y,
            min_z: bbox.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
    }

    // PORT-STUB: `Animal.pathTowards`; needs the unported pathfinder
    // (`world.pathfinder.toPosition`), so no path is produced yet.
    pub fn path_towards(
        &mut self,
        _world_map: &World,
        _target: Vec3,
        _range: f32,
    ) -> Result<(), PathError> {
        Ok(())
    }

    // PORT-STUB: `Animal.findWanderPath`; needs the unported pathfinder
    // (`world.pathfinder.toBlock`), so no path is produced yet.
    pub fn find_wander_path(
        &mut self,
        _world_map: &World,
        _rand: &mut JavaRandom,
    ) -> Result<(), PathError> {
        Ok(())
    }

    // PORT-STUB: `Animal.followPath`; needs the unported movement and
    // collision code, so path following is not modelled yet.
    pub fn follow_path(&mut self, _rand: &mut JavaRandom, _chase: Option<Chase>) {}

    // PORT-STUB: `Animal.idleActionState`; needs the unported despawn and
    // look code, so idle behavior is not modelled yet.
    pub fn idle_action_state(&mut self, _players: Players, _rand: &mut JavaRandom) {}

    // PORT-STUB: `Animal.clearPath` (the allocator argument is dropped).
    pub fn clear_path(&mut self) {
        self.path = None;
    }
}

// PORT-STUB: `Animal`'s own default `blockPathWeight` is not ported.
fn default_path_weight(_world_map: &World, _pos: BlockPos) -> f32 {
    0.0
}

// PORT-STUB: `Animal.PlayerView`.
#[derive(Clone, Copy, Debug)]
pub struct PlayerView {
    pub id: EntityId,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
}

impl Default for PlayerView {
    fn default() -> PlayerView {
        PlayerView {
            id: NO_ID,
            position: Vec3::ZERO,
            eye_height: 0.0,
            alive: false,
            height: 1.8,
        }
    }
}

// PORT-STUB: `Animal.Players`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

impl<'a> Players<'a> {
    pub fn of(views: &'a [PlayerView]) -> Players<'a> {
        Players { views }
    }

    pub fn one(view: &'a PlayerView) -> Players<'a> {
        Players {
            views: std::slice::from_ref(view),
        }
    }

    // PORT-STUB: `Players.closestTo`.
    pub fn closest_to(self, position: Vec3, range: f64) -> Option<PlayerView> {
        let mut nearest: Option<PlayerView> = None;
        let mut nearest_distance: f64 = -1.0;
        for view in self.views {
            let dx = view.position.x - position.x;
            let dy = view.position.y - position.y;
            let dz = view.position.z - position.z;
            let distance = dx * dx + dy * dy + dz * dz;
            if (range < 0.0 || distance < range * range)
                && (nearest_distance == -1.0 || distance < nearest_distance)
            {
                nearest_distance = distance;
                nearest = Some(*view);
            }
        }
        nearest
    }

    // PORT-STUB: `Players.byId`.
    pub fn by_id(self, id: EntityId) -> Option<PlayerView> {
        for view in self.views {
            if view.id == id {
                return Some(*view);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `src/game/mob.zig`, `src/game/Entities.zig`, `Wolf.zig` and
// `Player.zig` (the parts Monster.deliverAttack touches).
// ---------------------------------------------------------------------------

// PORT-STUB: `Animal.Attacker`, reduced to the fields Monster uses.
#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: EntityId,
    pub mob: EntityId,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: NO_ID,
            mob: NO_ID,
        }
    }
}

pub mod wolf {
    use super::*;

    // PORT-STUB: `Wolf.Quarry`.
    #[derive(Clone, Copy, Debug)]
    pub enum Quarry {
        Player(EntityId),
        Mob { type_id: u16, animal: *mut Animal },
    }

    // PORT-STUB: `Wolf.defendOwner`; the wolf AI that would be alerted is not
    // ported in this crate.
    pub fn defend_owner(
        _entities: &Entities,
        _victim: &Player,
        _attacker: Quarry,
        _pvp: bool,
    ) {
    }
}

// PORT-STUB: `Entities`, reduced to the quarry lookup.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entities;

impl Entities {
    // PORT-STUB: `Entities.quarryOf`; only the player branch is modelled.
    pub fn quarry_of(&self, source: Option<Attacker>) -> Option<wolf::Quarry> {
        let from = source?;
        if from.player != NO_ID {
            return Some(wolf::Quarry::Player(from.player));
        }
        None
    }
}

// PORT-STUB: `Player`, reduced to the health and damage entry point
// Monster.deliverAttack uses.
#[derive(Clone, Debug)]
pub struct Player {
    pub base: Entity,
    pub health: i32,
}

impl Player {
    pub fn new(position: Vec3) -> Player {
        Player {
            base: Entity::init(position, 0.6, 1.8),
            health: 20,
        }
    }

    // PORT-STUB: `Player.hurtByHostile`; `Player.damageFrom` (knockback,
    // invulnerability window, sounds) is not ported, so only the
    // difficulty-scaled damage applies.
    pub fn hurt_by_hostile(&mut self, world_map: &World, amount: i32, _source: Option<Vec3>) {
        let amount = world_map.difficulty.scale_hostile_damage(amount);
        if self.health <= 0 || amount == 0 {
            return;
        }
        self.health -= amount;
    }
}

// PORT-STUB: `mob.Tick`, reduced to the fields Monster.deliverAttack reads.
pub struct Tick<'a> {
    pub entities: *mut (),
    pub world_map: &'a World,
    pub roster: &'a [*mut Player],
    pub players: Players<'a>,
    pub rand: &'a mut JavaRandom,
}

impl Tick<'_> {
    // PORT-STUB: `Tick.playerById`.
    pub fn player_by_id(&self, id: EntityId) -> Option<&mut Player> {
        for &player in self.roster {
            // SAFETY: mirrors the Zig roster of mutable pointers; the caller
            // owns the players and keeps them alive for the tick.
            let player = unsafe { &mut *player };
            if player.base.id == id {
                return Some(player);
            }
        }
        None
    }
}

// PORT-STUB: `src/world/testing.zig` (`flatWorld`).
pub mod testing {
    use super::*;

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::Stone);
                    y += 1;
                }
            }
        }
        w
    }
}

// ---------------------------------------------------------------------------
// The port proper: `src/game/entity/Monster.zig`.
// ---------------------------------------------------------------------------

/// The `attack`/`attack_blocked` hook signature from the Zig struct.
pub type AttackFn = fn(&mut Monster, &mut Animal, &World, PlayerView, f32, &mut JavaRandom);

/// A hostile mob's shared AI state.
#[derive(Clone, Copy)]
pub struct Monster {
    pub attack_strength: i32,
    pub attack_time: i32,
    pub target: Option<EntityId>,
    pub pending_attack: bool,
    pub has_attacked: bool,
    pub needs_line_of_sight: bool,
    pub attack: AttackFn,
    pub attack_blocked: AttackFn,
}

pub const MAX_HEALTH: i32 = 20;
pub const ATTACK_COOLDOWN: i32 = 20;
pub const ATTACK_REACH: f32 = 2.0;
pub const SIGHT_RANGE: f64 = 16.0;
pub const BRIGHT_LIGHT: f32 = 0.5;
pub const SKY_SPAWN_ROLL: i32 = 32;
pub const BLOCK_SPAWN_ROLL: i32 = 8;

impl Default for Monster {
    fn default() -> Monster {
        Monster {
            attack_strength: 2,
            attack_time: 0,
            target: None,
            pending_attack: false,
            has_attacked: false,
            needs_line_of_sight: true,
            attack: Monster::strike,
            attack_blocked: Monster::ignore_blocked,
        }
    }
}

impl Monster {
    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        0.5 - light::brightness_at(world_map, pos, 0)
    }

    pub fn brightness_of(world_map: &World, animal: &Animal) -> f32 {
        let sample = animal.base.light_sample_position();
        light::brightness_at(
            world_map,
            BlockPos::new(sample[0], sample[1], sample[2]),
            0,
        )
    }

    pub fn can_see(animal: &Animal, world_map: &World, view: PlayerView) -> bool {
        let eye = Vec3::new(
            animal.base.position.x,
            animal.base.position.y + animal.eye_height(),
            animal.base.position.z,
        );
        let to_target = Vec3::new(
            view.position.x - eye.x,
            view.position.y + view.eye_height - eye.y,
            view.position.z - eye.z,
        );
        let reach = to_target.length_squared().sqrt();
        if reach == 0.0 {
            return true;
        }

        let along = Vec3::new(
            to_target.x / reach,
            to_target.y / reach,
            to_target.z / reach,
        );
        raycast::cast_collision(world_map, eye, along, reach).is_none()
    }

    pub fn can_spawn_here(animal: &Animal, world_map: &World, rand: &mut JavaRandom) -> bool {
        let x = util::floor_double(animal.base.position.x);
        let y = util::floor_double(animal.base.bounding_box().min_y);
        let z = util::floor_double(animal.base.position.z);

        if world_map.get_sky_light(BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(SKY_SPAWN_ROLL)
        {
            return false;
        }
        if light::level_at(world_map, BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(BLOCK_SPAWN_ROLL)
        {
            return false;
        }
        if (animal.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        let bbox = animal.base.bounding_box();
        !physics::is_box_obstructed(world_map, bbox) && !physics::is_any_liquid(world_map, bbox)
    }

    fn target_view(&self, players: Players) -> Option<PlayerView> {
        players.by_id(self.target?)
    }

    pub fn find_player_to_attack(
        &self,
        animal: &Animal,
        world_map: &World,
        players: Players,
        hostile: bool,
    ) -> Option<EntityId> {
        if !hostile {
            return None;
        }
        let view = players.closest_to(animal.base.position, SIGHT_RANGE)?;
        if self.needs_line_of_sight && !Monster::can_see(animal, world_map, view) {
            return None;
        }
        Some(view.id)
    }

    pub fn strike(
        &mut self,
        animal: &mut Animal,
        _world_map: &World,
        view: PlayerView,
        distance: f32,
        _rand: &mut JavaRandom,
    ) {
        if self.attack_time > 0 || distance >= ATTACK_REACH {
            return;
        }

        let bbox = animal.base.bounding_box();
        if view.position.y + view.height <= bbox.min_y || view.position.y >= bbox.max_y {
            return;
        }

        self.attack_time = ATTACK_COOLDOWN;
        self.pending_attack = true;
    }

    fn ignore_blocked(
        _self: &mut Monster,
        _animal: &mut Animal,
        _world_map: &World,
        _view: PlayerView,
        _distance: f32,
        _rand: &mut JavaRandom,
    ) {
    }

    pub fn begin_tick(&mut self, _animal: &mut Animal) {
        if self.attack_time > 0 {
            self.attack_time -= 1;
        }
    }

    fn path_to_target(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players,
    ) -> Result<(), PathError> {
        let Some(view) = self.target_view(players) else {
            return Ok(());
        };
        animal.path_towards(world_map, view.position, Animal::CHASE_PATH_RANGE)
    }

    pub fn update_action_state(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players,
        rand: &mut JavaRandom,
        hostile: bool,
    ) -> Result<(), PathError> {
        if Monster::brightness_of(world_map, animal) > BRIGHT_LIGHT {
            animal.entity_age += 2;
        }

        self.has_attacked = false;

        if self.target.is_none() {
            self.target = self.find_player_to_attack(animal, world_map, players, hostile);
            if self.target.is_some() {
                self.path_to_target(animal, world_map, players)?;
            }
        } else if let Some(view) = self.target_view(players) {
            if !view.alive {
                self.target = None;
            } else {
                let distance: f32 = animal.distance_squared_to(view.position).sqrt() as f32;
                if Monster::can_see(animal, world_map, view) {
                    let attack = self.attack;
                    attack(self, animal, world_map, view, distance, rand);
                } else {
                    let attack_blocked = self.attack_blocked;
                    attack_blocked(self, animal, world_map, view, distance, rand);
                }
            }
        }

        if self.has_attacked
            || self.target.is_none()
            || (animal.path.is_some() && rand.next_int_bound(20) != 0)
        {
            if !self.has_attacked
                && ((animal.path.is_none() && rand.next_int_bound(80) == 0)
                    || rand.next_int_bound(80) == 0)
            {
                animal.find_wander_path(world_map, rand)?;
            }
        } else {
            self.path_to_target(animal, world_map, players)?;
        }

        animal.pitch = 0.0;

        if animal.path.is_some() && rand.next_int_bound(100) != 0 {
            let chase: Option<Chase> = self.target_view(players).map(|view| Chase {
                position: view.position,
                eye_height: view.eye_height,
                ceased: self.has_attacked,
            });
            animal.follow_path(rand, chase);
        } else {
            animal.idle_action_state(players, rand);
            animal.clear_path();
        }

        Ok(())
    }

    pub fn deliver_attack(&mut self, animal: &mut Animal, context: Tick) {
        if !self.pending_attack {
            return;
        }
        self.pending_attack = false;

        let Some(target) = self.target else {
            return;
        };
        let Some(player) = context.player_by_id(target) else {
            return;
        };
        if player.health <= 0 {
            return;
        }
        if context.world_map.difficulty.scale_hostile_damage(self.attack_strength) != 0 {
            // SAFETY: `entities` is the opaque pointer `Mob.Tick` carries in
            // the Zig source; the caller guarantees it points at a live
            // `Entities`.
            let entities: &Entities = unsafe { &*context.entities.cast::<Entities>() };
            if let Some(from) = entities.quarry_of(Some(Attacker {
                position: animal.base.position,
                mob: animal.base.id,
                ..Attacker::default()
            })) {
                wolf::defend_owner(entities, player, from, context.world_map.pvp);
            }
        }
        player.hurt_by_hostile(
            context.world_map,
            self.attack_strength,
            Some(animal.base.position),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monster_reaches_only_a_player_standing_beside_it_and_then_waits_out_its_cooldown() {
        let w = testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = Animal::spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
            },
        );
        let mut monster = Monster {
            attack_strength: 5,
            ..Monster::default()
        };

        let beside = PlayerView {
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        (monster.attack)(&mut monster, &mut animal, &w, beside, 1.0, &mut rand);
        assert!(monster.pending_attack);
        assert_eq!(ATTACK_COOLDOWN, monster.attack_time);

        monster.pending_attack = false;
        (monster.attack)(&mut monster, &mut animal, &w, beside, 1.0, &mut rand);
        assert!(!monster.pending_attack);

        monster.attack_time = 0;
        (monster.attack)(&mut monster, &mut animal, &w, beside, ATTACK_REACH, &mut rand);
        assert!(!monster.pending_attack);

        let overhead = PlayerView {
            position: Vec3::new(8.5, 4.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        (monster.attack)(&mut monster, &mut animal, &w, overhead, 1.0, &mut rand);
        assert!(!monster.pending_attack);

        animal.base.position.y = 1.0;
    }

    #[test]
    fn a_monster_that_is_not_hostile_looks_for_nobody_to_attack() {
        let w = testing::flat_world(1);

        let animal = Animal::spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
            },
        );
        let monster = Monster::default();

        let player = PlayerView {
            id: 3,
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let players = Players::one(&player);

        assert!(monster.find_player_to_attack(&animal, &w, players, false).is_none());
        assert_eq!(
            3,
            monster.find_player_to_attack(&animal, &w, players, true).unwrap()
        );
    }

    #[test]
    fn a_monster_loses_sight_of_a_player_it_cannot_reach_through_a_wall() {
        let mut w = testing::flat_world(1);

        let animal = Animal::spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
            },
        );
        let monster = Monster::default();

        let player = PlayerView {
            id: 3,
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        assert!(Monster::can_see(&animal, &w, player));

        let mut y: i32 = 1;
        while y <= 4 {
            w.set_block(BlockPos::new(10, y, 8), Block::Stone);
            y += 1;
        }
        assert!(!Monster::can_see(&animal, &w, player));
        assert!(
            monster
                .find_player_to_attack(&animal, &w, Players::one(&player), true)
                .is_none()
        );

        let blind = Monster {
            needs_line_of_sight: false,
            ..monster
        };
        assert_eq!(
            3,
            blind
                .find_player_to_attack(&animal, &w, Players::one(&player), true)
                .unwrap()
        );
    }

    #[test]
    fn a_monster_only_spawns_in_the_dark_in_a_clear_dry_space() {
        let mut w = testing::flat_world(1);

        let mut rand = JavaRandom::new(4);
        let mut animal = Animal::spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
            },
        );
        animal.path_weight = Monster::block_path_weight;

        let mut dark_spawns: u32 = 0;
        for _ in 0..100 {
            if Monster::can_spawn_here(&animal, &w, &mut rand) {
                dark_spawns += 1;
            }
        }
        assert!(dark_spawns > 0);

        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 15);
        for _ in 0..100 {
            assert!(!Monster::can_spawn_here(&animal, &w, &mut rand));
        }

        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 0);
        w.set_block(BlockPos::new(8, 2, 8), Block::Stone);
        for _ in 0..100 {
            assert!(!Monster::can_spawn_here(&animal, &w, &mut rand));
        }
    }
}
