//! Port of `src/world/pathfinder.zig`.
//!
//! The A* search, its binary heap, the node bookkeeping and the mob
//! footprint maths mirror the Zig original operation for operation: the same
//! costs, the same neighbour order, the same jump/fall rules and the same
//! heap tie-breaking.
//!
//! `block.zig`, `Chunk.zig`, `World.zig` and `testing.zig` have not been ported
//! yet, so the smallest local shims covering exactly what the pathfinder
//! touches live further down, each marked `PORT-STUB:`.

use std::collections::HashMap;

use rosebed_core::math::util::{floor_double, floor_float};
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

pub struct Mob {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub width: f32,
    pub height: f32,
}

impl Mob {
    fn size(&self) -> Size {
        Size {
            x: floor_float(self.width + 1.0),
            y: floor_float(self.height + 1.0),
            z: floor_float(self.width + 1.0),
        }
    }

    fn footprint_offset(&self) -> f64 {
        ((self.width + 1.0) as i32) as f64 * 0.5
    }
}

pub struct Path {
    pub points: Vec<BlockPos>,
    pub index: usize,
}

impl Path {
    // `Path.deinit` frees `points` in the Zig original; Rust's `Drop` does
    // that automatically, so the method has no counterpart here.

    pub fn increment_index(&mut self) {
        self.index += 1;
    }

    pub fn is_finished(&self) -> bool {
        self.index >= self.points.len()
    }

    pub fn destination(&self) -> Option<BlockPos> {
        if self.points.is_empty() {
            return None;
        }
        Some(self.points[self.points.len() - 1])
    }

    pub fn position(&self, mob: &Mob) -> Vec3 {
        let offset = mob.footprint_offset();
        let point = self.points[self.index];
        Vec3::new(
            point.x as f64 + offset,
            point.y as f64,
            point.z as f64 + offset,
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Clearance {
    Blocked,
    Water,
    Lava,
    Open,
}

#[derive(Clone, Copy)]
struct Node {
    point: BlockPos,
    total_distance: f32,
    distance_to_next: f32,
    priority: f32,
    previous: Option<u32>,
    heap_index: Option<u32>,
    closed: bool,
}

impl Node {
    fn new(point: BlockPos) -> Node {
        Node {
            point,
            total_distance: 0.0,
            distance_to_next: 0.0,
            priority: 0.0,
            previous: None,
            heap_index: None,
            closed: false,
        }
    }
}

struct Finder<'a> {
    world_map: &'a World,
    nodes: Vec<Node>,
    lookup: HashMap<BlockPos, u32>,
    heap: Vec<u32>,
}

impl<'a> Finder<'a> {
    fn new(world_map: &'a World) -> Finder<'a> {
        Finder {
            world_map,
            nodes: Vec::new(),
            lookup: HashMap::new(),
            heap: Vec::new(),
        }
    }

    // `Finder.deinit` only frees `nodes`, `lookup` and `heap`; Rust drops
    // them automatically.

    fn open_point(&mut self, point: BlockPos) -> u32 {
        if let Some(&index) = self.lookup.get(&point) {
            return index;
        }

        let index: u32 = self.nodes.len() as u32;
        self.nodes.push(Node::new(point));
        self.lookup.insert(point, index);
        index
    }

    fn add_to_heap(&mut self, index: u32) {
        self.heap.push(index);
        let slot: u32 = (self.heap.len() - 1) as u32;
        self.nodes[index as usize].heap_index = Some(slot);
        self.sort_back(slot as usize);
    }

    fn dequeue(&mut self) -> u32 {
        let first = self.heap[0];
        let last = self.heap.pop().unwrap();
        if !self.heap.is_empty() {
            self.heap[0] = last;
            self.nodes[last as usize].heap_index = Some(0);
            self.sort_forward(0);
        }
        self.nodes[first as usize].heap_index = None;
        first
    }

    fn change_priority(&mut self, index: u32, priority: f32) {
        let previous = self.nodes[index as usize].priority;
        self.nodes[index as usize].priority = priority;
        let slot = self.nodes[index as usize].heap_index.unwrap() as usize;
        if priority < previous {
            self.sort_back(slot);
        } else {
            self.sort_forward(slot);
        }
    }

    fn sort_back(&mut self, start: usize) {
        let mut slot = start;
        let index = self.heap[slot];
        let priority = self.nodes[index as usize].priority;

        while slot > 0 {
            let parent = (slot - 1) >> 1;
            let parent_index = self.heap[parent];
            if priority >= self.nodes[parent_index as usize].priority {
                break;
            }
            self.heap[slot] = parent_index;
            self.nodes[parent_index as usize].heap_index = Some(slot as u32);
            slot = parent;
        }

        self.heap[slot] = index;
        self.nodes[index as usize].heap_index = Some(slot as u32);
    }

    fn sort_forward(&mut self, start: usize) {
        let mut slot = start;
        let index = self.heap[slot];
        let priority = self.nodes[index as usize].priority;
        let count = self.heap.len();

        loop {
            let left = 1 + (slot << 1);
            let right = left + 1;
            if left >= count {
                break;
            }

            let left_index = self.heap[left];
            let left_priority = self.nodes[left_index as usize].priority;
            let right_priority: f32 = if right >= count {
                f32::INFINITY
            } else {
                self.nodes[self.heap[right] as usize].priority
            };

            let chosen = if left_priority < right_priority {
                left
            } else {
                right
            };
            let chosen_priority = left_priority.min(right_priority);
            if chosen_priority >= priority {
                break;
            }

            let chosen_index = self.heap[chosen];
            self.heap[slot] = chosen_index;
            self.nodes[chosen_index as usize].heap_index = Some(slot as u32);
            slot = chosen;
        }

        self.heap[slot] = index;
        self.nodes[index as usize].heap_index = Some(slot as u32);
    }

    fn clearance(&self, base: BlockPos, size: Size) -> Clearance {
        for x in base.x..base.x + size.x {
            for y in base.y..base.y + size.y {
                for z in base.z..base.z + size.z {
                    let id = self.world_map.get_block(BlockPos::new(x, y, z));
                    if id == Block::Air {
                        continue;
                    }
                    let material = id.material();
                    if material.is_solid() {
                        return Clearance::Blocked;
                    }
                    if material == Material::Water {
                        return Clearance::Water;
                    }
                    if material == Material::Lava {
                        return Clearance::Lava;
                    }
                }
            }
        }
        Clearance::Open
    }

    fn safe_point(&mut self, base: BlockPos, size: Size, step_up: i32) -> Option<u32> {
        let mut y = base.y;
        let mut found: Option<u32> = None;

        if self.clearance(base, size) == Clearance::Open {
            found = Some(self.open_point(base));
        }

        if found.is_none()
            && step_up > 0
            && self.clearance(base.offset(0, step_up, 0), size) == Clearance::Open
        {
            y += step_up;
            found = Some(self.open_point(BlockPos::new(base.x, y, base.z)));
        }

        let mut found = found?;

        let mut dropped: i32 = 0;
        let mut below = Clearance::Blocked;
        while y > 0 {
            below = self.clearance(BlockPos::new(base.x, y - 1, base.z), size);
            if below != Clearance::Open {
                break;
            }

            dropped += 1;
            if dropped >= 4 {
                return None;
            }

            y -= 1;
            if y > 0 {
                found = self.open_point(BlockPos::new(base.x, y, base.z));
            }
        }

        if below == Clearance::Lava {
            return None;
        }
        Some(found)
    }

    fn find_options(
        &mut self,
        from: u32,
        size: Size,
        target: BlockPos,
        max_distance: f32,
        out: &mut [u32; 4],
    ) -> usize {
        let origin = self.nodes[from as usize].point;
        let step_up: i32 = if self.clearance(origin.offset(0, 1, 0), size) == Clearance::Open {
            1
        } else {
            0
        };

        let candidates = [
            origin.offset(0, 0, 1),
            origin.offset(-1, 0, 0),
            origin.offset(1, 0, 0),
            origin.offset(0, 0, -1),
        ];

        let mut count: usize = 0;
        for candidate in candidates {
            let Some(index) = self.safe_point(candidate, size, step_up) else {
                continue;
            };
            let node = self.nodes[index as usize];
            if node.closed {
                continue;
            }
            if node.point.distance_to(target) >= max_distance {
                continue;
            }
            out[count] = index;
            count += 1;
        }
        count
    }

    fn build_path(&self, end: u32) -> Vec<BlockPos> {
        let mut length: usize = 1;
        let mut walk = end;
        while let Some(previous) = self.nodes[walk as usize].previous {
            length += 1;
            walk = previous;
        }

        let mut points = vec![BlockPos::new(0, 0, 0); length];
        let mut slot = length;
        walk = end;
        loop {
            slot -= 1;
            points[slot] = self.nodes[walk as usize].point;
            match self.nodes[walk as usize].previous {
                Some(previous) => walk = previous,
                None => break,
            }
        }
        points
    }

    fn search(
        &mut self,
        start: u32,
        target: u32,
        size: Size,
        max_distance: f32,
    ) -> Option<Vec<BlockPos>> {
        let target_point = self.nodes[target as usize].point;

        self.nodes[start as usize].total_distance = 0.0;
        self.nodes[start as usize].distance_to_next =
            self.nodes[start as usize].point.distance_to(target_point);
        self.nodes[start as usize].priority = self.nodes[start as usize].distance_to_next;
        self.add_to_heap(start);

        let mut closest = start;
        let mut options = [0u32; 4];

        while !self.heap.is_empty() {
            let current = self.dequeue();
            let current_point = self.nodes[current as usize].point;
            if current_point == target_point {
                return Some(self.build_path(target));
            }

            if current_point.distance_to(target_point)
                < self.nodes[closest as usize].point.distance_to(target_point)
            {
                closest = current;
            }

            self.nodes[current as usize].closed = true;
            let count = self.find_options(current, size, target_point, max_distance, &mut options);

            for &option in &options[..count] {
                let total = self.nodes[current as usize].total_distance
                    + current_point.distance_to(self.nodes[option as usize].point);
                let assigned = self.nodes[option as usize].heap_index.is_some();
                if assigned && total >= self.nodes[option as usize].total_distance {
                    continue;
                }

                self.nodes[option as usize].previous = Some(current);
                self.nodes[option as usize].total_distance = total;
                self.nodes[option as usize].distance_to_next =
                    self.nodes[option as usize].point.distance_to(target_point);

                if assigned {
                    self.change_priority(
                        option,
                        total + self.nodes[option as usize].distance_to_next,
                    );
                } else {
                    self.nodes[option as usize].priority =
                        total + self.nodes[option as usize].distance_to_next;
                    self.add_to_heap(option);
                }
            }
        }

        if closest == start {
            return None;
        }
        Some(self.build_path(closest))
    }
}

pub fn to_position(
    world_map: &World,
    mob: &Mob,
    target_x: f64,
    target_y: f64,
    target_z: f64,
    max_distance: f32,
) -> Option<Path> {
    let mut finder = Finder::new(world_map);

    let start = finder.open_point(BlockPos::new(
        floor_double(mob.min_x),
        floor_double(mob.min_y),
        floor_double(mob.min_z),
    ));
    let target = finder.open_point(BlockPos::new(
        floor_double(target_x - (mob.width / 2.0) as f64),
        floor_double(target_y),
        floor_double(target_z - (mob.width / 2.0) as f64),
    ));

    let points = finder.search(start, target, mob.size(), max_distance)?;
    Some(Path { points, index: 0 })
}

pub fn to_block(world_map: &World, mob: &Mob, pos: BlockPos, max_distance: f32) -> Option<Path> {
    to_position(
        world_map,
        mob,
        (pos.x as f32 + 0.5) as f64,
        (pos.y as f32 + 0.5) as f64,
        (pos.z as f32 + 0.5) as f64,
        max_distance,
    )
}

// ---------------------------------------------------------------------------
// Local shims for not-yet-ported dependencies.
// ---------------------------------------------------------------------------

// PORT-STUB: `Block` and `Material` are a minimal subset of
// `src/world/block.zig` covering exactly what pathfinder.zig touches:
// `.air`, `.stone`, `.stationary_lava`, `Block.material()`,
// `Material.isSolid()` and comparisons against `.water` / `.lava`.
// The discriminants match the real block ids (air = 0, stone = 1,
// stationary_lava = 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air = 0,
    Stone = 1,
    StationaryLava = 11,
}

// PORT-STUB: subset of `block.zig`'s `Material` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Air,
    Rock,
    Water,
    Lava,
}

impl Material {
    // PORT-STUB: `Material.blocksGrass` restricted to the variants above.
    pub fn blocks_grass(self) -> bool {
        !matches!(self, Material::Air)
    }

    // PORT-STUB: `Material.isLiquid`.
    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    // PORT-STUB: `Material.isSolid`.
    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }
}

impl Block {
    // PORT-STUB: `Block.material` for the vanilla subset above.
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone => Material::Rock,
            Block::StationaryLava => Material::Lava,
        }
    }
}

// PORT-STUB: `Chunk` from `src/world/Chunk.zig`, reduced to the block array,
// its width/height and the same `(x << 11) | (z << 7) | y` indexing.
pub const CHUNK_WIDTH: i32 = 16; // Chunk.width
pub const CHUNK_HEIGHT: i32 = 128; // Chunk.height

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
}

impl Chunk {
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; (CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH) as usize],
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Chunk::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Chunk::block_index(x, y, z)] = id;
    }
}

// PORT-STUB: `World` from `src/world/World.zig`, reduced to a chunk map with
// the same `getBlock`/`setBlock` bounds and out-of-chunk rules. The original's
// last-chunk cache is an optimisation only and is omitted.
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

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return Block::Air;
        }
        let Some(chunk) = self.get_chunk(
            pos.x.div_euclid(CHUNK_WIDTH),
            pos.z.div_euclid(CHUNK_WIDTH),
        ) else {
            return Block::Air;
        };
        chunk.get_block(
            pos.x.rem_euclid(CHUNK_WIDTH) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            pos.x.div_euclid(CHUNK_WIDTH),
            pos.z.div_euclid(CHUNK_WIDTH),
        ) else {
            return;
        };
        chunk.set_block(
            pos.x.rem_euclid(CHUNK_WIDTH) as u32,
            pos.y as u32,
            pos.z.rem_euclid(CHUNK_WIDTH) as u32,
            id,
        );
    }
}

// PORT-STUB: `testing.flatWorld` from `src/world/testing.zig`.
#[cfg(test)]
fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();

    let chunk = w.create_chunk(0, 0);
    for x in 0..CHUNK_WIDTH as u32 {
        for z in 0..CHUNK_WIDTH as u32 {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x, y, z, Block::Stone);
                y += 1;
            }
        }
    }
    w
}

#[cfg(test)]
fn pig_at(x: f64, y: f64, z: f64) -> Mob {
    Mob {
        min_x: x - 0.45,
        min_y: y,
        min_z: z - 0.45,
        width: 0.9,
        height: 0.9,
    }
}

#[cfg(test)]
fn walled_world(floor_height: u32) -> World {
    let mut w = flat_world(floor_height);

    let top = floor_height as i32;
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            w.set_block(BlockPos::new(x, top, z), Block::Stone);
            w.set_block(BlockPos::new(x, top + 1, z), Block::Stone);
        }
    }
    w
}

#[cfg(test)]
fn carve(w: &mut World, top: i32, x0: i32, x1: i32, z0: i32, z1: i32) {
    for x in x0..=x1 {
        for z in z0..=z1 {
            w.set_block(BlockPos::new(x, top, z), Block::Air);
            w.set_block(BlockPos::new(x, top + 1, z), Block::Air);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pig_sized_mob_walks_a_straight_line_across_open_ground() {
        let w = flat_world(1);

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(10, 1, 8), 16.0).unwrap();

        assert_eq!(7, path.points.len());
        assert_eq!(BlockPos::new(4, 1, 8), path.points[0]);
        assert_eq!(
            BlockPos::new(10, 1, 8),
            path.points[path.points.len() - 1]
        );
    }

    #[test]
    fn a_wall_in_the_way_is_routed_around_through_the_gap() {
        let mut w = walled_world(1);

        carve(&mut w, 1, 2, 12, 2, 14);
        let mut z: i32 = 2;
        while z <= 12 {
            w.set_block(BlockPos::new(7, 1, z), Block::Stone);
            w.set_block(BlockPos::new(7, 2, z), Block::Stone);
            z += 1;
        }

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(10, 1, 8), 16.0).unwrap();

        assert_eq!(
            BlockPos::new(10, 1, 8),
            path.points[path.points.len() - 1]
        );

        let mut went_around = false;
        for point in &path.points {
            assert!(!(point.x == 7 && point.z <= 12));
            if point.z >= 13 {
                went_around = true;
            }
        }
        assert!(went_around);
    }

    #[test]
    fn a_one_block_rise_is_stepped_up_onto() {
        let mut w = flat_world(1);

        for x in 6..=10 {
            for z in 6..=10 {
                w.set_block(BlockPos::new(x, 1, z), Block::Stone);
            }
        }

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(8, 2, 8), 16.0).unwrap();

        assert_eq!(BlockPos::new(8, 2, 8), path.points[path.points.len() - 1]);
    }

    #[test]
    fn a_lava_moat_is_never_crossed() {
        let mut w = walled_world(1);

        carve(&mut w, 1, 2, 13, 7, 9);
        for z in 7..=9 {
            w.set_block(BlockPos::new(7, 1, z), Block::StationaryLava);
        }

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(12, 1, 8), 16.0);
        if let Some(path) = path {
            for point in &path.points {
                assert!(point.x < 7);
            }
        }
    }

    #[test]
    fn a_drop_of_more_than_three_blocks_is_not_taken() {
        let mut w = walled_world(9);

        carve(&mut w, 9, 2, 13, 7, 9);
        for x in 7..=9 {
            for z in 7..=9 {
                for y in 1..9 {
                    w.set_block(BlockPos::new(x, y, z), Block::Air);
                }
            }
        }

        let path = to_block(&w, &pig_at(4.5, 9.0, 8.5), BlockPos::new(12, 9, 8), 16.0);
        if let Some(path) = path {
            for point in &path.points {
                assert!(point.x < 7);
            }
        }
    }

    #[test]
    fn an_unreachable_target_still_yields_the_closest_approach() {
        let mut w = walled_world(1);

        carve(&mut w, 1, 2, 8, 7, 9);

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(12, 1, 8), 16.0).unwrap();

        let end = path.destination().unwrap();
        assert_eq!(8, end.x);
    }

    #[test]
    fn the_walked_position_is_centred_in_the_block_for_a_pig_sized_mob() {
        let w = flat_world(1);

        let path = to_block(&w, &pig_at(4.5, 1.0, 8.5), BlockPos::new(6, 1, 8), 16.0).unwrap();

        let position = path.position(&pig_at(4.5, 1.0, 8.5));
        assert!((4.5 - position.x).abs() < 1.0e-9);
        assert!((8.5 - position.z).abs() < 1.0e-9);
    }
}
