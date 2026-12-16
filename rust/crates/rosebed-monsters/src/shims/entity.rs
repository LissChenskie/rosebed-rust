//! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.
//!
//! Keeps the fields and geometric helpers the monster files reach. The
//! collision move is a simplified axis sweep against full solid blocks; the
//! remote-position interpolation, walking sounds and web/soul-sand dragging of
//! the original are not shimmed.

use rosebed_core::math::util;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::world::World;

pub type Id = u32;
pub const NO_ID: Id = 0;

pub const CAUGHT_FIRE_TICKS: i32 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireContact {
    None,
    Sizzled,
}

/// `Entity.stepFireContact`.
pub fn step_fire_contact(fire: &mut i32, resistance: i32, burning: bool, wet: bool) -> FireContact {
    if burning {
        if !wet {
            *fire += 1;
            if *fire == 0 {
                *fire = CAUGHT_FIRE_TICKS;
            }
        }
    } else if *fire <= 0 {
        *fire = -resistance;
    }

    if wet && *fire > 0 {
        *fire = -resistance;
        return FireContact::Sizzled;
    }
    FireContact::None
}

#[derive(Clone, Debug)]
pub struct Entity {
    pub id: Id,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub blocked_horizontally: bool,
    pub in_water: bool,
    pub in_web: bool,
    pub sneaking: bool,
    pub triggers_walking: bool,
    pub distance_walked: f32,
    pub prev_distance_walked: f32,
    pub next_step_distance: i32,
    pub stepped_on: Option<[i32; 3]>,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
    pub y_size: f64,
    /// PORT-STUB: the original is `?Remote`; nothing in this crate reads its
    /// payload, only whether a remote controller is attached.
    pub remote: Option<Remote>,
}

/// PORT-STUB: the remote interpolation payload is not shimmed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Remote;

#[derive(Clone, Copy, Debug, Default)]
pub struct Moved {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub blocked_x: bool,
    pub blocked_y: bool,
    pub blocked_z: bool,
}

impl Entity {
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            on_ground: false,
            blocked_horizontally: false,
            in_water: false,
            in_web: false,
            sneaking: false,
            triggers_walking: true,
            distance_walked: 0.0,
            prev_distance_walked: 0.0,
            next_step_distance: 1,
            stepped_on: None,
            width,
            height,
            step_height: 0.0,
            y_size: 0.0,
            remote: None,
        }
    }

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

    pub fn light_sample_position(&self) -> [i32; 3] {
        [
            util::floor_double(self.position.x),
            util::floor_double(self.position.y + self.height * 0.66),
            util::floor_double(self.position.z),
        ]
    }

    pub fn is_on_ladder(&self, world: &World) -> bool {
        world.get_block(BlockPos::new(
            util::floor_double(self.position.x),
            util::floor_double(self.bounding_box().min_y),
            util::floor_double(self.position.z),
        )) == crate::shims::block::Block::Ladder
    }

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }

    pub fn update_water_state(&mut self, world: &World) {
        // PORT-STUB: the flowing-water push is not shimmed; only the
        // in-water flag the monster files read is kept.
        self.in_water =
            crate::shims::physics::is_any_liquid(world, self.bounding_box().expand(0.0, -0.4, 0.0));
    }

    /// PORT-STUB: simplified axis-by-axis collision against full solid blocks.
    pub fn move_entity(&mut self, world: &World) -> Moved {
        let requested_x = self.motion.x;
        let requested_y = self.motion.y;
        let requested_z = self.motion.z;

        let mut moved = Moved::default();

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
                if let Some(block_box) = world
                    .get_block(BlockPos::new(x, y, z))
                    .collision_box(x, y, z)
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

/// `Entity.wrapDegrees`.
pub fn wrap_degrees(value: f32) -> f32 {
    let mut wrapped = value;
    while wrapped < -180.0 {
        wrapped += 360.0;
    }
    while wrapped >= 180.0 {
        wrapped -= 360.0;
    }
    wrapped
}
