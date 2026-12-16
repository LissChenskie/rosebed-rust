// PORT-STUB: minimal stand-in for `src/game/raycast.zig`.
//!
//! `rosebed-game-physics::raycast` is the real port, but `cast` takes that
//! crate's concrete `shim::world::World`/`shim::block::Block`, not
//! `rosebed-world`'s `World` or `rosebed-block`'s `Block`. Player.zig only
//! calls `raycast.cast` (from `thirdPersonDistance`), so only the targeting
//! ray with `hit_liquids = false` is extracted, with the original voxel
//! traversal and bounds intersection.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;

use super::world::World;
use rosebed_block::block::{Block, Bounds, Side};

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
        let base: f64 = cell[axis] as f64;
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

fn stops_ray(id: Block, metadata: u8, hit_liquids: bool) -> bool {
    if id == Block::air || id == Block::fire {
        return false;
    }
    if id.is_liquid() {
        return hit_liquids && metadata == 0;
    }
    true
}

pub fn cast(
    world_map: &World,
    origin: Vec3,
    direction: [f32; 3],
    max_distance: f64,
) -> Option<Hit> {
    let start = [origin.x, origin.y, origin.z];
    let along = [
        direction[0] as f64,
        direction[1] as f64,
        direction[2] as f64,
    ];

    let mut cell = [
        util::floor_double(start[0]),
        util::floor_double(start[1]),
        util::floor_double(start[2]),
    ];

    for _ in 0..MAX_STEPS {
        let id = world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2]));
        let metadata = world_map.get_block_metadata(BlockPos::new(cell[0], cell[1], cell[2]));
        if stops_ray(id, metadata, false) {
            if let Some(hit) = bounds_hit(
                id.selection_bounds(metadata),
                cell,
                start,
                along,
                max_distance,
            ) {
                return Some(Hit {
                    pos: BlockPos::new(cell[0], cell[1], cell[2]),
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
            let boundary: f64 =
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
