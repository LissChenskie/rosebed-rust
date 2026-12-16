//! Thin adapter over the real `rosebed-entity` port.
//!
//! `Entity` and its pure helpers come straight from `rosebed-entity`. Only the
//! world-coupled bits (`move_entity`, `update_water_state`, `is_on_ladder`)
//! remain here as an extension trait: the real `Entity` methods take
//! `rosebed-entity`'s own `shim::world::World`, not `rosebed-world::World`, so
//! they cannot be called from this crate. The collision sweep below keeps the
//! simplified full-cube behavior the monster tests were carried over with.

use rosebed_core::math::Aabb;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;

use rosebed_block::block::Block;
use rosebed_world::world::World;

pub use rosebed_entity::entity::{
    CAUGHT_FIRE_TICKS, Entity, FireContact, Id, Moved, NO_ID, step_fire_contact, wrap_degrees,
};

pub trait EntityExt {
    fn is_on_ladder_in(&self, world: &World) -> bool;
    fn update_water_state_in(&mut self, world: &World);
    fn move_entity(&mut self, world: &World) -> Moved;
}

impl EntityExt for Entity {
    fn is_on_ladder_in(&self, world: &World) -> bool {
        world.get_block(BlockPos::new(
            util::floor_double(self.position.x),
            util::floor_double(self.bounding_box().min_y),
            util::floor_double(self.position.z),
        )) == Block::ladder
    }

    fn update_water_state_in(&mut self, world: &World) {
        // PORT-STUB: the flowing-water push is not modelled; only the
        // in-water flag the monster files read is kept.
        self.in_water =
            crate::shims::physics::is_any_liquid(world, self.bounding_box().expand(0.0, -0.4, 0.0));
    }

    /// PORT-STUB: simplified axis-by-axis collision against full solid blocks.
    fn move_entity(&mut self, world: &World) -> Moved {
        let requested_x = self.motion.x;
        let requested_y = self.motion.y;
        let requested_z = self.motion.z;

        let mut moved = Moved {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
            blocked_x: false,
            blocked_y: false,
            blocked_z: false,
        };

        let mut box_ = self.bounding_box();
        let mut dy = requested_y;
        if dy != 0.0 {
            for block_box in solid_boxes_in(world, box_.add_coord(0.0, dy, 0.0)) {
                dy = block_box.calculate_y_offset(box_, dy);
            }
            box_ = box_.offset(0.0, dy, 0.0);
            self.position.y += dy;
            moved.dy = dy;
        }

        let mut dx = requested_x;
        if dx != 0.0 {
            for block_box in solid_boxes_in(world, box_.add_coord(dx, 0.0, 0.0)) {
                dx = block_box.calculate_x_offset(box_, dx);
            }
            box_ = box_.offset(dx, 0.0, 0.0);
            self.position.x += dx;
            moved.dx = dx;
        }

        let mut dz = requested_z;
        if dz != 0.0 {
            for block_box in solid_boxes_in(world, box_.add_coord(0.0, 0.0, dz)) {
                dz = block_box.calculate_z_offset(box_, dz);
            }
            self.position.z += dz;
            moved.dz = dz;
        }

        moved.blocked_x = dx != requested_x;
        moved.blocked_y = dy != requested_y;
        moved.blocked_z = dz != requested_z;

        self.on_ground = moved.blocked_y && requested_y < 0.0;
        self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
        if moved.blocked_x {
            self.motion.x = 0.0;
        }
        if moved.blocked_y {
            self.motion.y = 0.0;
        }
        if moved.blocked_z {
            self.motion.z = 0.0;
        }

        moved
    }
}

fn solid_boxes_in(world: &World, box_: Aabb) -> Vec<Aabb> {
    let mut out = Vec::new();
    let min_x = util::floor_double(box_.min_x);
    let max_x = util::floor_double(box_.max_x + 1.0);
    let min_y = util::floor_double(box_.min_y);
    let max_y = util::floor_double(box_.max_y + 1.0);
    let min_z = util::floor_double(box_.min_z);
    let max_z = util::floor_double(box_.max_z + 1.0);
    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                if let Some(block_box) =
                    collision_box(world.get_block(BlockPos::new(x, y, z)), x, y, z)
                {
                    if block_box.intersects(box_) {
                        out.push(block_box);
                    }
                }
            }
        }
    }
    out
}

fn collision_box(id: Block, x: i32, y: i32, z: i32) -> Option<Aabb> {
    if !id.is_solid() {
        return None;
    }
    Some(Aabb::new(
        x as f64,
        y as f64,
        z as f64,
        x as f64 + 1.0,
        y as f64 + 1.0,
        z as f64 + 1.0,
    ))
}
