//! PORT-STUB: adapter for `src/game/physics.zig`.
//!
//! `rosebed-game-physics` exposes its queries only for its own
//! `shim::world::World` container (that crate depends on `rosebed-core`
//! alone), which is not `rosebed-world::World` and has no conversion to it in
//! the dependency crates. Only the two queries `Animal.canSpawnHere` uses are
//! kept, preserving the original cell iteration ranges.

use rosebed_core::math::util::floor_double;
use rosebed_core::math::Aabb;
use rosebed_core::world::block_pos::BlockPos;

use super::world::{World, HEIGHT};

pub fn is_box_obstructed(world_map: &World, box_: Aabb) -> bool {
    let min_x = floor_double(box_.min_x);
    let max_x = floor_double(box_.max_x);
    let min_y = (floor_double(box_.min_y) - 1).clamp(0, HEIGHT as i32 - 1);
    let max_y = floor_double(box_.max_y).clamp(0, HEIGHT as i32 - 1);
    let min_z = floor_double(box_.min_z);
    let max_z = floor_double(box_.max_z);

    for x in min_x..=max_x {
        for y in min_y..=max_y {
            for z in min_z..=max_z {
                let id = world_map.get_block(BlockPos::new(x, y, z));
                if !id.has_collision() {
                    continue;
                }
                let block_box = Aabb::new(
                    x as f64,
                    y as f64,
                    z as f64,
                    x as f64 + 1.0,
                    y as f64 + 1.0,
                    z as f64 + 1.0,
                );
                if block_box.intersects(box_) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_any_liquid(world_map: &World, box_: Aabb) -> bool {
    let mut min_x = floor_double(box_.min_x);
    let mut min_y = floor_double(box_.min_y);
    let mut min_z = floor_double(box_.min_z);
    let max_x = floor_double(box_.max_x + 1.0);
    let max_y = floor_double(box_.max_y + 1.0);
    let max_z = floor_double(box_.max_z + 1.0);

    if box_.min_x < 0.0 {
        min_x -= 1;
    }
    if box_.min_y < 0.0 {
        min_y -= 1;
    }
    if box_.min_z < 0.0 {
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
