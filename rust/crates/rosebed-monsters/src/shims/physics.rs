//! PORT-STUB: minimal stand-in for the pieces of `src/game/physics.zig` the
//! monster files reach.
//!
//! `rosebed-game-physics` is the real port, but its functions take that
//! crate's own internal `World`/`Block` shims; only the pure
//! `walk_acceleration` is re-exported from it here. Box queries scan the full
//! blocks overlapping the box; flowing fluids, special shapes and entity
//! collision are not modelled.

use rosebed_core::math::Aabb;
use rosebed_core::math::util;

use crate::shims::world::World;
use rosebed_block::block::Block;

pub fn ground_friction(world_map: &World, box_: Aabb, x: f64, z: f64, air_friction: f32) -> f32 {
    let below = world_map.get_block(rosebed_core::world::block_pos::BlockPos::new(
        util::floor_double(x),
        util::floor_double(box_.min_y) - 1,
        util::floor_double(z),
    ));
    let slipperiness = if below == Block::air {
        0.6
    } else {
        below.slipperiness()
    };
    slipperiness * air_friction
}

pub use rosebed_game_physics::physics::walk_acceleration;

pub fn is_box_obstructed(world_map: &World, box_: Aabb) -> bool {
    for_each_block_in(world_map, box_, |block| block.is_opaque_cube())
}

pub fn is_any_liquid(world_map: &World, box_: Aabb) -> bool {
    for_each_block_in(world_map, box_, |block| block.is_liquid())
}

pub fn is_in_lava(world_map: &World, box_: Aabb) -> bool {
    for_each_block_in(world_map, box_, |block| block == Block::stationary_lava)
}

pub fn is_bounding_box_burning(world_map: &World, box_: Aabb) -> bool {
    for_each_block_in(world_map, box_, |block| block == Block::fire)
}

pub fn is_inside_water(world_map: &World, x: f64, y: f64, z: f64) -> bool {
    world_map.get_block(rosebed_core::world::block_pos::BlockPos::new(
        util::floor_double(x),
        util::floor_double(y),
        util::floor_double(z),
    )) == Block::stationary_water
}

fn for_each_block_in(
    world_map: &World,
    box_: Aabb,
    mut predicate: impl FnMut(Block) -> bool,
) -> bool {
    let min_x = util::floor_double(box_.min_x);
    let max_x = util::floor_double(box_.max_x + 1.0);
    let min_y = util::floor_double(box_.min_y);
    let max_y = util::floor_double(box_.max_y + 1.0);
    let min_z = util::floor_double(box_.min_z);
    let max_z = util::floor_double(box_.max_z + 1.0);
    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                if predicate(
                    world_map.get_block(rosebed_core::world::block_pos::BlockPos::new(x, y, z)),
                ) {
                    return true;
                }
            }
        }
    }
    false
}
