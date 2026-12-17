// PORT-STUB: port of the subset of `src/game/raycast.zig` the two ported files
// use (`cast`, `castWith`, `castBlocks`). The full port lives in
// `rosebed-game-physics`, which is typed over `rosebed-world::World` and does
// not build in this workspace yet (its `rosebed-world` chain reaches the
// broken `rosebed-terrain`); this copy keeps the exact traversal so targeting
// behaves like the original.

use rosebed_core::math::{Vec3, util};
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::world::{Block, Bounds, Metadata, Side, World};

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub pos: BlockPos,
    pub face: Side,
    pub distance: f64,
}

#[derive(Clone, Copy, Debug)]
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

pub fn cast(
    world_map: &World,
    origin: Vec3,
    direction: [f32; 3],
    max_distance: f64,
) -> Option<Hit> {
    cast_with(world_map, origin, direction, max_distance, false)
}

fn stops_ray(id: Block, metadata: Metadata, hit_liquids: bool) -> bool {
    if id == Block::air || id == Block::fire {
        return false;
    }
    if id.is_liquid() {
        return hit_liquids && metadata == 0;
    }
    true
}

pub fn cast_with(
    world_map: &World,
    origin: Vec3,
    direction: [f32; 3],
    max_distance: f64,
    hit_liquids: bool,
) -> Option<Hit> {
    cast_stopping(
        world_map,
        origin,
        Vec3::new(
            direction[0] as f64,
            direction[1] as f64,
            direction[2] as f64,
        ),
        max_distance,
        hit_liquids,
    )
}

pub fn cast_blocks(
    world_map: &World,
    origin: Vec3,
    direction: Vec3,
    max_distance: f64,
) -> Option<Hit> {
    cast_stopping(world_map, origin, direction, max_distance, false)
}

fn cast_stopping(
    world_map: &World,
    origin: Vec3,
    direction: Vec3,
    max_distance: f64,
    hit_liquids: bool,
) -> Option<Hit> {
    let start = [origin.x, origin.y, origin.z];
    let along = [direction.x, direction.y, direction.z];

    let mut cell = [
        util::floor_double(start[0]),
        util::floor_double(start[1]),
        util::floor_double(start[2]),
    ];

    for _ in 0..MAX_STEPS {
        let id = world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2]));
        let metadata = world_map.get_block_metadata(BlockPos::new(cell[0], cell[1], cell[2]));
        if stops_ray(id, metadata, hit_liquids) {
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
