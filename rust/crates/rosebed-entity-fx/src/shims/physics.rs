// PORT-STUB: `src/game/physics.zig` - the plain axis sweep and
// `isBoxInMaterial`. Collision boxes are full 1x1x1 cubes because that is all
// the shim world can hold; stepping, fluid flow and the other helpers are not
// needed by the ported modules.
#![allow(dead_code)]

use rosebed_core::math::Aabb;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;

use super::world::{CHUNK_HEIGHT, Material, World};

pub const MAX_COLLIDING_BOXES: usize = 64;

pub struct MoveResult {
    pub aabb: Aabb,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}

fn colliding_boxes(world_map: &World, query: Aabb) -> Vec<Aabb> {
    let min_x = util::floor_double(query.min_x);
    let max_x = util::floor_double(query.max_x);
    let min_y = (util::floor_double(query.min_y) - 1).clamp(0, CHUNK_HEIGHT as i32 - 1);
    let max_y = util::floor_double(query.max_y).clamp(0, CHUNK_HEIGHT as i32 - 1);
    let min_z = util::floor_double(query.min_z);
    let max_z = util::floor_double(query.max_z);

    let mut boxes = Vec::new();
    'outer: for x in min_x..=max_x {
        for y in min_y..=max_y {
            for z in min_z..=max_z {
                let id = world_map.get_block(BlockPos::new(x, y, z));
                if !id.has_collision() {
                    continue;
                }
                boxes.push(Aabb::new(
                    x as f64,
                    y as f64,
                    z as f64,
                    x as f64 + 1.0,
                    y as f64 + 1.0,
                    z as f64 + 1.0,
                ));
                if boxes.len() == MAX_COLLIDING_BOXES {
                    break 'outer;
                }
            }
        }
    }
    boxes
}

/// `physics.moveEntityAmong` without obstacles.
pub fn move_entity_among(world_map: &World, aabb: Aabb, dx: f64, dy: f64, dz: f64) -> MoveResult {
    let broad = aabb.add_coord(dx, dy, dz);
    let boxes = colliding_boxes(world_map, broad);

    let mut result = aabb;

    let mut moved_y = dy;
    for b in &boxes {
        moved_y = b.calculate_y_offset(result, moved_y);
    }
    result = result.offset(0.0, moved_y, 0.0);

    let mut moved_x = dx;
    for b in &boxes {
        moved_x = b.calculate_x_offset(result, moved_x);
    }
    result = result.offset(moved_x, 0.0, 0.0);

    let mut moved_z = dz;
    for b in &boxes {
        moved_z = b.calculate_z_offset(result, moved_z);
    }
    result = result.offset(0.0, 0.0, moved_z);

    MoveResult {
        aabb: result,
        dx: moved_x,
        dy: moved_y,
        dz: moved_z,
    }
}

/// `physics.isBoxInMaterial`, carried over line for line.
pub fn is_box_in_material(world_map: &World, box_: Aabb, material: Material) -> bool {
    let min_x = util::floor_double(box_.min_x);
    let max_x = util::floor_double(box_.max_x + 1.0);
    let min_y = util::floor_double(box_.min_y);
    let max_y = util::floor_double(box_.max_y + 1.0);
    let min_z = util::floor_double(box_.min_z);
    let max_z = util::floor_double(box_.max_z + 1.0);

    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                let pos = BlockPos::new(x, y, z);
                if world_map.get_block(pos).material() != material {
                    continue;
                }
                let meta = world_map.get_block_metadata(pos);
                let top = (y + 1) as f64;
                let surface = if meta < 8 {
                    top - meta as f64 / 8.0
                } else {
                    top
                };
                if surface >= box_.min_y {
                    return true;
                }
            }
        }
    }
    false
}
