//! Port of `src/game/entity/Fireball.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;

use crate::projectile::{self, BubbleTrail, ProjectileBody};
use crate::shim::entity::{Entity, Id};
use crate::shim::raycast::{self, Hit};
use crate::shim::world::World;

#[derive(Clone, Debug)]
pub struct Fireball {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub acceleration: Vec3,
    pub shooter: Id,
    pub ticks_in_air: i32,
    pub dead: bool,
}

pub const SIZE: f64 = 1.0;
pub const HIT_BORDER: f64 = 0.3;
pub const OWNER_GRACE_TICKS: i32 = 25;
pub const EXPLOSION_SIZE: f32 = 1.0;
pub const EXPLOSION_IS_FLAMING: bool = true;
pub const BUBBLES_PER_TRAIL: usize = 4;

const LAUNCH_SPEED: f64 = 0.1;
const LAUNCH_SPREAD: f64 = 0.4;
const DRAG: f64 = 0.95;
const WATER_DRAG: f64 = 0.8;
const SMOKE_LIFT: f64 = 0.5;
const VOID_FLOOR: f64 = -64.0;
const FLOAT_PI: f64 = std::f32::consts::PI as f64;

impl Fireball {
    /// Rust stand-in for Zig's struct-literal defaults: `base` is the only
    /// field without one.
    pub fn new(base: Entity) -> Fireball {
        Fireball {
            base,
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            acceleration: Vec3::ZERO,
            shooter: crate::shim::entity::NO_ID,
            ticks_in_air: 0,
            dead: false,
        }
    }
}

impl ProjectileBody for Fireball {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }

    fn yaw(&self) -> f32 {
        self.yaw
    }

    fn set_yaw(&mut self, value: f32) {
        self.yaw = value;
    }

    fn pitch(&self) -> f32 {
        self.pitch
    }

    fn set_pitch(&mut self, value: f32) {
        self.pitch = value;
    }

    fn prev_yaw(&self) -> f32 {
        self.prev_yaw
    }

    fn set_prev_yaw(&mut self, value: f32) {
        self.prev_yaw = value;
    }

    fn prev_pitch(&self) -> f32 {
        self.prev_pitch
    }

    fn set_prev_pitch(&mut self, value: f32) {
        self.prev_pitch = value;
    }
}

pub fn shot_by(from: Vec3, shooter: Id, toward: Vec3, rand: &mut JavaRandom) -> Fireball {
    let x = toward.x + rand.next_gaussian() * LAUNCH_SPREAD;
    let y = toward.y + rand.next_gaussian() * LAUNCH_SPREAD;
    let z = toward.z + rand.next_gaussian() * LAUNCH_SPREAD;
    let length: f64 = ((x * x + y * y + z * z).sqrt() as f32) as f64;

    let mut ball = Fireball::new(Entity::init(from, SIZE, SIZE));
    ball.shooter = shooter;
    ball.acceleration = Vec3::new(
        x / length * LAUNCH_SPEED,
        y / length * LAUNCH_SPEED,
        z / length * LAUNCH_SPEED,
    );
    ball
}

impl Fireball {
    pub fn settle(&mut self, world_map: &World) {
        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.base.update_water_state(world_map);
        if self.base.position.y < VOID_FLOOR {
            self.dead = true;
        }
        self.ticks_in_air += 1;
    }

    pub fn block_impact(&self, world_map: &World) -> Option<Hit> {
        let motion = self.base.motion;
        let reach = motion.length_squared().sqrt();
        if reach == 0.0 {
            return None;
        }

        let along = Vec3::new(motion.x / reach, motion.y / reach, motion.z / reach);
        raycast::cast_blocks(world_map, self.base.position, along, reach)
    }

    pub fn smoke_trail_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + SMOKE_LIFT,
            self.base.position.z,
        )
    }

    pub fn fly(&mut self) -> Option<BubbleTrail> {
        self.base.position.x += self.base.motion.x;
        self.base.position.y += self.base.motion.y;
        self.base.position.z += self.base.motion.z;

        let motion = self.base.motion;
        let flat: f64 = ((motion.x * motion.x + motion.z * motion.z).sqrt() as f32) as f64;
        self.yaw = (motion.x.atan2(motion.z) * 180.0 / FLOAT_PI) as f32;
        self.pitch = (motion.y.atan2(flat) * 180.0 / FLOAT_PI) as f32;

        projectile::smooth_rotation(self);

        let trail = projectile::bubble_trail(self);

        let factor: f64 = if self.base.in_water { WATER_DRAG } else { DRAG };
        self.base.motion.x = (self.base.motion.x + self.acceleration.x) * factor;
        self.base.motion.y = (self.base.motion.y + self.acceleration.y) * factor;
        self.base.motion.z = (self.base.motion.z + self.acceleration.z) * factor;

        trail
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
    }

    pub fn render_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::block::Block;
    use crate::shim::world::testing::flat_world;
    use crate::shim::world::{Chunk, World};

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_fireball_leaves_with_a_tenth_of_a_block_of_acceleration_roughly_toward_the_target() {
        let mut rand = JavaRandom::new(5);
        let ball = shot_by(
            Vec3::new(8.0, 40.0, 8.0),
            1,
            Vec3::new(0.0, 0.0, 20.0),
            &mut rand,
        );

        let speed = (ball.acceleration.x * ball.acceleration.x
            + ball.acceleration.y * ball.acceleration.y
            + ball.acceleration.z * ball.acceleration.z)
            .sqrt();
        approx(0.1, speed, 1.0e-6);
        assert!(ball.acceleration.z > 0.09);

        assert_eq!(0.0, ball.base.motion.x);
        assert_eq!(0.0, ball.base.motion.z);
    }

    #[test]
    fn the_aim_scatters_around_the_line_to_the_target() {
        let mut rand = JavaRandom::new(11);

        let mut spread_seen = false;
        for _ in 0..50 {
            let ball = shot_by(
                Vec3::new(8.0, 40.0, 8.0),
                1,
                Vec3::new(0.0, 0.0, 20.0),
                &mut rand,
            );
            if ball.acceleration.x != 0.0 {
                spread_seen = true;
            }
            assert!(ball.acceleration.z > 0.0);
        }
        assert!(spread_seen);
    }

    #[test]
    fn a_fireball_speeds_up_along_its_aim_and_never_falls() {
        let mut w = World::init();
        let _ = w.create_chunk(0, 0);

        let mut rand = JavaRandom::new(3);
        let mut ball = shot_by(
            Vec3::new(8.0, 40.0, 8.0),
            1,
            Vec3::new(0.0, 0.0, 20.0),
            &mut rand,
        );

        let mut last_speed: f64 = 0.0;
        for _ in 0..20 {
            ball.settle(&w);
            assert!(ball.fly().is_none());

            let speed = ball.base.motion.z.abs();
            assert!(speed > last_speed);
            last_speed = speed;

            assert!(ball.base.motion.y * ball.acceleration.y >= 0.0);
        }

        assert!(ball.base.position.z > 8.0);
        assert_eq!(20, ball.ticks_in_air);
    }

    #[test]
    fn a_fireball_aimed_at_a_wall_reports_where_it_would_strike_it() {
        let mut w = flat_world(1);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(12, 5, 8, Block::Stone);

        let mut ball = Fireball::new(Entity::init(Vec3::new(8.5, 5.5, 8.5), SIZE, SIZE));
        ball.base.motion = Vec3::new(4.0, 0.0, 0.0);

        ball.settle(&w);
        let hit = ball.block_impact(&w).unwrap();
        assert_eq!(12, hit.pos.x);

        ball.base.motion = Vec3::new(-4.0, 0.0, 0.0);
        assert!(ball.block_impact(&w).is_none());
    }

    #[test]
    fn a_fireball_trails_bubbles_once_it_is_under_water() {
        let mut w = flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..Chunk::WIDTH as u32 {
                for z in 0..Chunk::WIDTH as u32 {
                    let mut y: u32 = 1;
                    while y < 8 {
                        chunk.set_block(x, y, z, Block::StationaryWater);
                        y += 1;
                    }
                }
            }
        }

        let mut ball = Fireball::new(Entity::init(Vec3::new(8.5, 4.0, 8.5), SIZE, SIZE));
        ball.base.motion = Vec3::new(0.0, 0.0, 0.5);

        ball.settle(&w);
        assert!(ball.base.in_water);
        assert!(ball.fly().is_some());
    }
}
