//! Port of `src/game/entity/Boat.zig`.
//!
//! The boat's own logic is ported operation for operation, on top of the real
//! `rosebed-entity`, `rosebed-game-physics`, `rosebed-world`, `rosebed-block`
//! and `rosebed-player` ports.

use std::f64::consts::PI;

use rosebed_block::block::Material;
use rosebed_core::math;
use rosebed_core::math::util::floor_double;
use rosebed_core::world::JavaRandom;
use rosebed_entity::entity::{Entity, Id as EntityId, NO_ID};
use rosebed_entity_nbt::entity_nbt;
use rosebed_game_physics::physics;
use rosebed_player::player;
use rosebed_world::world::World;

pub const WIDTH: f64 = 1.5;
pub const HEIGHT: f64 = 0.6;
pub const Y_OFFSET: f64 = HEIGHT / 2.0;
pub const MOUNTED_OFFSET: f64 = -0.3;
pub const RIDER_REACH: f64 = 0.4;

pub const BUOYANCY_SLICES: usize = 5;
pub const DAMAGE_PER_HIT: i32 = 10;
pub const BREAK_DAMAGE: i32 = 40;
pub const HIT_TICKS: i32 = 10;
pub const PLANK_DROPS: usize = 3;
pub const STICK_DROPS: usize = 2;
pub const WAKE_SPEED: f64 = 0.15;
pub const MAX_YAW_STEP: f64 = 20.0;
pub const COLLISION_REACH: f64 = 0.2;

const SINK_PULL: f64 = 0.04;
const FLOAT_LIFT: f64 = 0.007;
const RIDER_PUSH: f64 = 0.2;
const SPEED_CAP: f64 = 0.4;
const GROUND_DRAG: f64 = 0.5;
const HORIZONTAL_DRAG: f64 = 0.99;
const VERTICAL_DRAG: f64 = 0.95;
const TURN_THRESHOLD: f64 = 0.001;
const SPLASH_DROP: f64 = 0.125;
const CORNER_REACH: f64 = 0.8;

#[derive(Clone, Debug)]
pub struct Boat {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub damage: i32,
    pub time_since_hit: i32,
    pub rock_direction: i32,
    pub rider: EntityId,
    pub dead: bool,
}

pub fn spawn(position: math::Vec3) -> Boat {
    let mut base = Entity::init(position, WIDTH, HEIGHT);
    base.triggers_walking = false;
    Boat {
        base,
        yaw: 0.0,
        pitch: 0.0,
        prev_yaw: 0.0,
        prev_pitch: 0.0,
        damage: 0,
        time_since_hit: 0,
        rock_direction: 1,
        rider: NO_ID,
        dead: false,
    }
}

impl Boat {
    pub fn submerged_fraction(&self, world_map: &World) -> f64 {
        let box_ = self.base.bounding_box();
        let span = box_.max_y - box_.min_y;
        let mut submerged: f64 = 0.0;

        for slice in 0..BUOYANCY_SLICES {
            let from = slice as f64;
            let to = (slice + 1) as f64;
            let slices = BUOYANCY_SLICES as f64;
            let low = box_.min_y + span * from / slices - SPLASH_DROP;
            let high = box_.min_y + span * to / slices - SPLASH_DROP;
            let layer = math::Aabb::new(box_.min_x, low, box_.min_z, box_.max_x, high, box_.max_z);
            if physics::is_box_in_material(world_map, layer, Material::Water) {
                submerged += 1.0 / slices;
            }
        }

        submerged
    }

    pub fn tick(&mut self, world_map: &World, rider_motion: Option<math::Vec3>) -> Step {
        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;

        if self.time_since_hit > 0 {
            self.time_since_hit -= 1;
        }
        if self.damage > 0 {
            self.damage -= 1;
        }

        let submerged = self.submerged_fraction(world_map);
        if submerged < 1.0 {
            self.base.motion.y += SINK_PULL * (submerged * 2.0 - 1.0);
        } else {
            if self.base.motion.y < 0.0 {
                self.base.motion.y /= 2.0;
            }
            self.base.motion.y += FLOAT_LIFT;
        }

        if let Some(push) = rider_motion {
            self.base.motion.x += push.x * RIDER_PUSH;
            self.base.motion.z += push.z * RIDER_PUSH;
        }

        self.base.motion.x = self.base.motion.x.clamp(-SPEED_CAP, SPEED_CAP);
        self.base.motion.z = self.base.motion.z.clamp(-SPEED_CAP, SPEED_CAP);

        if self.base.on_ground {
            self.base.motion.x *= GROUND_DRAG;
            self.base.motion.y *= GROUND_DRAG;
            self.base.motion.z *= GROUND_DRAG;
        }

        let _ = self.base.r#move(world_map);

        let speed = (self.base.motion.x * self.base.motion.x
            + self.base.motion.z * self.base.motion.z)
            .sqrt();

        let mut step = Step {
            speed,
            broke_up: false,
        };
        if self.base.blocked_horizontally && speed > WAKE_SPEED {
            step.broke_up = true;
            self.dead = true;
        } else {
            self.base.motion.x *= HORIZONTAL_DRAG;
            self.base.motion.y *= VERTICAL_DRAG;
            self.base.motion.z *= HORIZONTAL_DRAG;
        }

        self.pitch = 0.0;
        self.settle_yaw();
        step
    }

    fn settle_yaw(&mut self) {
        let mut target: f64 = self.yaw as f64;
        let back_x = self.base.prev_position.x - self.base.position.x;
        let back_z = self.base.prev_position.z - self.base.position.z;
        if back_x * back_x + back_z * back_z > TURN_THRESHOLD {
            target = (back_z.atan2(back_x) * 180.0 / PI) as f32 as f64;
        }

        let mut delta = target - self.yaw as f64;
        while delta >= 180.0 {
            delta -= 360.0;
        }
        while delta < -180.0 {
            delta += 360.0;
        }
        self.yaw += delta.clamp(-MAX_YAW_STEP, MAX_YAW_STEP) as f32;
    }

    pub fn collide_with(&mut self, other: &mut Boat) {
        let mut dx = other.base.position.x - self.base.position.x;
        let mut dz = other.base.position.z - self.base.position.z;

        // Entity.applyEntityCollision takes the larger of the two gaps and square-roots that,
        // not the distance between the boats. Kept as vanilla has it.
        let widest = dx.abs().max(dz.abs());
        if widest < 0.01 {
            return;
        }

        let spread = widest.sqrt();
        dx /= spread;
        dz /= spread;
        let scale = (1.0 / spread).min(1.0);
        dx *= scale * SHOVE;
        dz *= scale * SHOVE;

        self.base.motion.x -= dx;
        self.base.motion.z -= dz;
        other.base.motion.x += dx;
        other.base.motion.z += dz;
    }

    pub fn hurt(&mut self, amount: i32) -> bool {
        if self.dead {
            return true;
        }
        self.rock_direction = -self.rock_direction;
        self.time_since_hit = HIT_TICKS;
        self.damage += amount * DAMAGE_PER_HIT;
        if self.damage > BREAK_DAMAGE {
            self.dead = true;
        }
        true
    }

    pub fn rider_position(&self) -> math::Vec3 {
        let radians = self.yaw as f64 * PI / 180.0;
        math::Vec3::new(
            self.base.position.x + radians.cos() * RIDER_REACH,
            self.base.position.y + Y_OFFSET + MOUNTED_OFFSET + player::RIDER_Y_OFFSET,
            self.base.position.z + radians.sin() * RIDER_REACH,
        )
    }

    pub fn wake_at(&self, rand: &mut JavaRandom) -> Wake {
        let radians = self.yaw as f64 * PI / 180.0;
        let along = radians.cos();
        let across = radians.sin();
        let drift: f64 = (rand.next_float() * 2.0 - 1.0) as f64;
        let side: f64 = ((rand.next_int_bound(2) * 2 - 1) as f64) * 0.7;

        let surface = self.base.position.y + Y_OFFSET - SPLASH_DROP;
        let position = if rand.next_boolean() {
            math::Vec3::new(
                self.base.position.x - along * drift * 0.8 + across * side,
                surface,
                self.base.position.z - across * drift * 0.8 - along * side,
            )
        } else {
            math::Vec3::new(
                self.base.position.x + along + across * drift * 0.7,
                surface,
                self.base.position.z + across - along * drift * 0.7,
            )
        };

        Wake {
            position,
            motion: self.base.motion,
        }
    }

    pub fn wake_count(speed: f64) -> usize {
        if speed <= WAKE_SPEED {
            return 0;
        }
        (1.0 + speed * 60.0).floor() as usize
    }

    pub fn crushed_snow(&self, corner: usize) -> [i32; 3] {
        let across = (corner % 2) as f64;
        let along = (corner / 2) as f64;
        [
            floor_double(self.base.position.x + (across - 0.5) * CORNER_REACH),
            floor_double(self.base.position.y + Y_OFFSET),
            floor_double(self.base.position.z + (along - 0.5) * CORNER_REACH),
        ]
    }

    pub fn to_record(&self) -> entity_nbt::Boat {
        entity_nbt::Boat {
            base: entity_nbt::Base {
                position: self.base.position,
                motion: self.base.motion,
                yaw: self.yaw,
                pitch: self.pitch,
                on_ground: self.base.on_ground,
                ..entity_nbt::Base::default()
            },
        }
    }

    pub fn from_record(record: entity_nbt::Boat) -> Boat {
        let mut this = spawn(record.base.position);
        this.base.motion = record.base.motion;
        this.base.on_ground = record.base.on_ground;
        this.yaw = record.base.yaw;
        this.pitch = record.base.pitch;
        this.prev_yaw = record.base.yaw;
        this.prev_pitch = record.base.pitch;
        this
    }
}

const SHOVE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    pub position: math::Vec3,
    pub motion: math::Vec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    pub speed: f64,
    pub broke_up: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block;
    use rosebed_chunk::chunk::WIDTH as CHUNK_WIDTH;

    use crate::testing::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_boat_out_of_water_sinks_and_one_in_water_is_held_up() {
        let mut w = flat_world(4);

        let mut dry = spawn(math::Vec3::new(8.5, 20.0, 8.5));
        let _ = dry.tick(&w, None);
        assert!(dry.base.motion.y < 0.0);

        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                w.get_chunk_mut(0, 0)
                    .unwrap()
                    .set_block(x as u32, 4, z as u32, Block::stationary_water);
            }
        }

        let mut sunk = spawn(math::Vec3::new(8.5, 4.0, 8.5));
        approx(0.8, sunk.submerged_fraction(&w), 1.0e-9);
        let _ = sunk.tick(&w, None);
        assert!(sunk.base.motion.y > 0.0);

        let mut floating = spawn(math::Vec3::new(8.5, 4.2, 8.5));
        for _ in 0..80 {
            let _ = floating.tick(&w, None);
        }
        assert!(floating.base.position.y > 4.0);
        assert!(floating.base.position.y < 6.0);
        assert!(floating.submerged_fraction(&w) > 0.0);
    }

    #[test]
    fn a_riders_push_drives_the_boat_but_never_past_the_speed_cap() {
        let w = flat_world(4);

        let mut boat = spawn(math::Vec3::new(8.5, 20.0, 8.5));
        for _ in 0..80 {
            let _ = boat.tick(&w, Some(math::Vec3::new(10.0, 0.0, 10.0)));
        }

        assert!(boat.base.motion.x <= 0.4);
        assert!(boat.base.motion.z <= 0.4);
        assert!(boat.base.motion.x > 0.3);
    }

    #[test]
    fn two_overlapping_boats_shove_each_other_apart() {
        let mut left = spawn(math::Vec3::new(8.0, 64.0, 8.5));
        let mut right = spawn(math::Vec3::new(8.9, 64.0, 8.5));

        right.collide_with(&mut left);

        assert!(right.base.motion.x > 0.0);
        assert!(left.base.motion.x < 0.0);
        approx(right.base.motion.x, -left.base.motion.x, 1.0e-12);
        approx(0.0, right.base.motion.z, 1.0e-12);
    }

    #[test]
    fn a_boat_breaks_up_after_enough_damage_and_shrugs_off_a_little() {
        let mut light = spawn(math::Vec3::new(0.0, 0.0, 0.0));
        let _ = light.hurt(1);
        assert_eq!(10, light.damage);
        assert_eq!(-1, light.rock_direction);
        assert_eq!(10, light.time_since_hit);
        assert!(!light.dead);

        let mut doomed = spawn(math::Vec3::new(0.0, 0.0, 0.0));
        let _ = doomed.hurt(5);
        assert!(doomed.dead);
    }

    #[test]
    fn the_rider_sits_ahead_of_the_boats_centre_along_its_heading() {
        let mut boat = spawn(math::Vec3::new(8.5, 64.0, 8.5));
        boat.yaw = 0.0;
        let east = boat.rider_position();
        approx(8.9, east.x, 1.0e-9);
        approx(63.5, east.y, 1.0e-9);
        approx(8.5, east.z, 1.0e-9);

        boat.yaw = 90.0;
        let south = boat.rider_position();
        approx(8.5, south.x, 1.0e-9);
        approx(8.9, south.z, 1.0e-9);
    }

    #[test]
    fn a_boat_turns_toward_where_it_came_from_no_more_than_twenty_degrees_a_tick() {
        let w = flat_world(4);

        let mut boat = spawn(math::Vec3::new(8.5, 20.0, 8.5));
        boat.yaw = 0.0;
        boat.base.motion = math::Vec3::new(0.0, 0.0, 0.3);
        let _ = boat.tick(&w, None);

        assert!((boat.yaw - boat.prev_yaw).abs() <= 20.0);
        assert!(boat.yaw < 0.0);
    }

    #[test]
    fn the_four_corners_a_boat_crushes_snow_under_straddle_its_position() {
        let boat = spawn(math::Vec3::new(9.0, 64.0, 9.0));

        let mut seen_x: [i32; 4] = [0; 4];
        let mut seen_z: [i32; 4] = [0; 4];
        for corner in 0..4 {
            let cell = boat.crushed_snow(corner);
            seen_x[corner] = cell[0];
            seen_z[corner] = cell[1 + 1];
            assert_eq!(64, cell[1]);
        }

        assert_eq!([8, 9, 8, 9], seen_x);
        assert_eq!([8, 8, 9, 9], seen_z);
    }
}
