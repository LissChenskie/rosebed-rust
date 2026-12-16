//! PORT-STUB: minimal local stand-in for `src/game/raycast.zig`.
//!
//! The voxel walk is kept operation for operation; block selection bounds are
//! full cubes because the block shim has no partial shapes.

use rosebed_core::math::Vec3;
use rosebed_core::math::util::floor_double;

use crate::shim::world::{Block, BlockPos, World};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    west,
    down,
    north,
    east,
    up,
    south,
}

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

const max_steps: u32 = 200;

const low_faces: [Side; 3] = [Side::west, Side::down, Side::north];
const high_faces: [Side; 3] = [Side::east, Side::up, Side::south];

fn bounds_hit(
    min: [f64; 3],
    max: [f64; 3],
    cell: [i32; 3],
    origin: [f64; 3],
    direction: [f64; 3],
    max_distance: f64,
) -> Option<BoundsHit> {
    let mut entry: f64 = 0.0;
    let mut exit = max_distance;
    let mut entry_face = Side::down;
    let mut exit_face = Side::down;
    let mut entered = false;

    for axis in 0..3 {
        let base = cell[axis] as f64;
        let low = base + min[axis];
        let high = base + max[axis];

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
            entry_face = if to_low < to_high { low_faces[axis] } else { high_faces[axis] };
            entered = true;
        }
        if far < exit {
            exit = far;
            exit_face = if to_low < to_high { high_faces[axis] } else { low_faces[axis] };
        }
    }

    if entry > exit {
        return None;
    }
    Some(BoundsHit { face: if entered { entry_face } else { exit_face }, distance: entry })
}

pub fn cast(world_map: &World, origin: Vec3, direction: [f32; 3], max_distance: f64) -> Option<Hit> {
    cast_with(world_map, origin, direction, max_distance, false)
}

fn stops_ray(id: Block, metadata: u8, hit_liquids: bool) -> bool {
    if id == Block::air || id == Block::fire {
        return false;
    }
    if id.is_liquid() {
        return hit_liquids && metadata == 0;
    }
    true
}

enum StopRule {
    Targeting(bool),
    Collision,
}

fn stops(rule: &StopRule, id: Block, metadata: u8) -> bool {
    match rule {
        StopRule::Targeting(hit_liquids) => stops_ray(id, metadata, *hit_liquids),
        StopRule::Collision => id.has_collision(),
    }
}

pub fn cast_with(
    world_map: &World,
    origin: Vec3,
    direction: [f32; 3],
    max_distance: f64,
    hit_liquids: bool,
) -> Option<Hit> {
    let widened = Vec3::new(direction[0] as f64, direction[1] as f64, direction[2] as f64);
    cast_stopping(world_map, origin, widened, max_distance, StopRule::Targeting(hit_liquids))
}

pub fn cast_collision(
    world_map: &World,
    origin: Vec3,
    direction: Vec3,
    max_distance: f64,
) -> Option<Hit> {
    cast_stopping(world_map, origin, direction, max_distance, StopRule::Collision)
}

pub fn cast_blocks(
    world_map: &World,
    origin: Vec3,
    direction: Vec3,
    max_distance: f64,
) -> Option<Hit> {
    cast_stopping(world_map, origin, direction, max_distance, StopRule::Targeting(false))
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

    for _ in 0..max_steps {
        let pos = BlockPos::new(cell[0], cell[1], cell[2]);
        let id = world_map.get_block(pos);
        let metadata = world_map.get_block_metadata(pos);
        if stops(&rule, id, metadata) {
            let bounds = id.selection_bounds(metadata);
            if let Some(hit) = bounds_hit(
                [bounds.min_x, bounds.min_y, bounds.min_z],
                [bounds.max_x, bounds.max_y, bounds.max_z],
                cell,
                start,
                along,
                max_distance,
            ) {
                return Some(Hit { pos, face: hit.face, distance: hit.distance });
            }
        }

        let mut crossed = f64::INFINITY;
        let mut axis: usize = 3;
        for candidate in 0..3 {
            if along[candidate] == 0.0 {
                continue;
            }
            let boundary = (cell[candidate] + if along[candidate] > 0.0 { 1 } else { 0 }) as f64;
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
