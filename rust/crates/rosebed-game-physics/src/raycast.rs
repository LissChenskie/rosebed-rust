//! Port of `src/game/raycast.zig`.

use rosebed_core::math::{Vec3, util};
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::{Block, Bounds, Metadata, Side};
use crate::shim::world::World;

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

pub fn cast(world_map: &World, origin: Vec3, direction: [f32; 3], max_distance: f64) -> Option<Hit> {
    cast_with(world_map, origin, direction, max_distance, false)
}

fn stops_ray(id: Block, metadata: Metadata, hit_liquids: bool) -> bool {
    if id == Block::Air || id == Block::Fire {
        return false;
    }
    if id.is_liquid() {
        return hit_liquids && metadata == 0;
    }
    true
}

#[derive(Clone, Copy)]
enum StopRule {
    Targeting(bool),
    Collision,
}

fn stops(rule: StopRule, id: Block, metadata: Metadata) -> bool {
    match rule {
        StopRule::Targeting(hit_liquids) => stops_ray(id, metadata, hit_liquids),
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
    cast_stopping(
        world_map,
        origin,
        widened,
        max_distance,
        StopRule::Targeting(hit_liquids),
    )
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
        util::floor_double(start[0]),
        util::floor_double(start[1]),
        util::floor_double(start[2]),
    ];

    for _ in 0..MAX_STEPS {
        let id = world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2]));
        let metadata = world_map.get_block_metadata(BlockPos::new(cell[0], cell[1], cell[2]));
        if stops(rule, id, metadata) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(dead_code)]
    fn test_world_with_floor() -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..crate::shim::world::Chunk::WIDTH {
            for z in 0..crate::shim::world::Chunk::WIDTH {
                chunk.set_block(x, 5, z, Block::Stone);
            }
        }
        w
    }

    #[test]
    fn aiming_past_a_wall_torch_targets_the_wall_behind_it() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(10, 5, 8, Block::Stone);
        chunk.set_block(9, 5, 8, Block::Torch);
        chunk.set_block_metadata(9, 5, 8, 2);

        let on_torch = cast(&w, Vec3::new(5.0, 5.5, 8.5), [1.0, 0.0, 0.0], 20.0).unwrap();
        assert_eq!(9, on_torch.pos.x);
        assert_eq!(Side::West, on_torch.face);

        let beside_torch = cast(&w, Vec3::new(5.0, 5.5, 8.9), [1.0, 0.0, 0.0], 20.0).unwrap();
        assert_eq!(10, beside_torch.pos.x);
        assert_eq!(Side::West, beside_torch.face);

        let above_torch = cast(&w, Vec3::new(5.0, 5.9, 8.5), [1.0, 0.0, 0.0], 20.0).unwrap();
        assert_eq!(10, above_torch.pos.x);
    }

    #[test]
    fn a_standing_torch_is_only_targetable_down_its_own_narrow_column() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 5, 8, Block::Stone);
        chunk.set_block(8, 6, 8, Block::Torch);
        chunk.set_block_metadata(8, 6, 8, 5);

        let centred = cast(&w, Vec3::new(8.5, 12.0, 8.5), [0.0, -1.0, 0.0], 20.0).unwrap();
        assert_eq!(6, centred.pos.y);
        assert_eq!(Side::Up, centred.face);

        let off_centre = cast(&w, Vec3::new(8.9, 12.0, 8.5), [0.0, -1.0, 0.0], 20.0).unwrap();
        assert_eq!(5, off_centre.pos.y);
        assert_eq!(Side::Up, off_centre.face);
    }

    #[test]
    fn fire_cannot_be_targeted_so_the_ray_carries_on_to_the_block_behind_it() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 5, 8, Block::Stone);
        chunk.set_block(8, 6, 8, Block::Fire);

        let hit = cast(&w, Vec3::new(8.5, 12.0, 8.5), [0.0, -1.0, 0.0], 20.0).unwrap();
        assert_eq!(5, hit.pos.y);
        assert_eq!(Side::Up, hit.face);
    }

    #[test]
    fn a_snow_layer_is_only_hit_within_its_eighth_of_a_block() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(10, 5, 8, Block::Stone);
        chunk.set_block(9, 5, 8, Block::SnowLayer);

        let low = cast(&w, Vec3::new(5.0, 5.05, 8.5), [1.0, 0.0, 0.0], 20.0).unwrap();
        assert_eq!(9, low.pos.x);

        let high = cast(&w, Vec3::new(5.0, 5.5, 8.5), [1.0, 0.0, 0.0], 20.0).unwrap();
        assert_eq!(10, high.pos.x);
    }

    #[test]
    fn standing_inside_a_plant_still_targets_it_by_the_face_the_ray_leaves_through() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 5, 8, Block::TallGrass);

        let hit = cast(&w, Vec3::new(8.5, 5.4, 8.5), [0.0, -1.0, 0.0], 20.0).unwrap();
        assert_eq!(8, hit.pos.x);
        assert_eq!(5, hit.pos.y);
        assert_eq!(Side::Down, hit.face);
    }
}
