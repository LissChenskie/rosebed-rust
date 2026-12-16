// PORT-STUB: `src/game/Entity.zig` - the fields, ticks and plain movement
// these effects use. `move` mirrors `physics.moveEntityAmong` through
// full-cube collision boxes; stepping, cobwebs, sneaking, soul sand, walking
// bookkeeping and step sounds are not observable from the ported modules.
#![allow(dead_code)]

use rosebed_core::math::Aabb;
use rosebed_core::math::Vec3;

use super::physics;
use super::world::World;

/// `Entity.Id`.
pub type Id = u32;
pub const NO_ID: Id = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entity {
    pub id: Id,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub blocked_horizontally: bool,
    pub triggers_walking: bool,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
    pub y_size: f64,
}

impl Default for Entity {
    fn default() -> Entity {
        Entity {
            id: NO_ID,
            position: Vec3::ZERO,
            prev_position: Vec3::ZERO,
            motion: Vec3::ZERO,
            on_ground: false,
            blocked_horizontally: false,
            triggers_walking: true,
            width: 0.0,
            height: 0.0,
            step_height: 0.0,
            y_size: 0.0,
        }
    }
}

/// `Entity.Moved`.
#[derive(Clone, Copy, Debug, PartialEq)]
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
            position,
            prev_position: position,
            width,
            height,
            ..Entity::default()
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

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }

    pub fn render_position(&self, partial_ticks: f32) -> Vec3 {
        self.prev_position.lerp(self.position, partial_ticks as f64)
    }

    pub fn r#move(&mut self, world_map: &World) -> Moved {
        let dx = self.motion.x;
        let dy = self.motion.y;
        let dz = self.motion.z;

        self.y_size *= 0.4;
        let result = physics::move_entity_among(world_map, self.bounding_box(), dx, dy, dz);

        self.position = Vec3::new(
            (result.aabb.min_x + result.aabb.max_x) / 2.0,
            result.aabb.min_y,
            (result.aabb.min_z + result.aabb.max_z) / 2.0,
        );

        let moved = Moved {
            dx: result.dx,
            dy: result.dy,
            dz: result.dz,
            blocked_x: dx != result.dx,
            blocked_y: dy != result.dy,
            blocked_z: dz != result.dz,
        };

        self.on_ground = moved.blocked_y && dy < 0.0;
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
