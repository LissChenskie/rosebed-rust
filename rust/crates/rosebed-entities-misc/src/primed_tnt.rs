//! Port of `src/game/entity/PrimedTnt.zig`.

use std::f64::consts::PI;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::JavaRandom;

use crate::shim::entity::Entity;
use crate::shim::world::World;

pub struct PrimedTnt {
    pub base: Entity,
    pub fuse: i32,
}

pub const SIZE: f64 = 0.98;
pub const EXPLOSION_SIZE: f32 = 4.0;
pub const EXPLOSION_IS_FLAMING: bool = false;
pub const FLASH_PERIOD: i32 = 5;
pub const SMOKE_LIFT: f64 = 0.5;
pub const SWELL_TICKS: f32 = 10.0;
pub const SWELL_SCALE: f32 = 0.3;
pub const FLASH_FADE_TICKS: f32 = 100.0;
pub const FLASH_ALPHA: f32 = 0.8;

const GRAVITY: f64 = 0.04;
const DRAG: f64 = 0.98;
const GROUND_FRICTION: f64 = 0.7;
const GROUND_BOUNCE: f64 = -0.5;
const SPAWN_LIFT: f64 = 0.2;
const SPAWN_DRIFT: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Burning,
    Exploded,
}

impl PrimedTnt {
    pub fn spawn_in_block(pos: BlockPos, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        PrimedTnt::spawn(
            Vec3::new(
                pos.x as f64 + 0.5,
                pos.y as f64 + 0.5 - SIZE / 2.0,
                pos.z as f64 + 0.5,
            ),
            fuse,
            rand,
        )
    }

    pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        let mut base = Entity::init(position, SIZE, SIZE);
        base.triggers_walking = false;
        let angle = rand.next_float() as f64 * PI * 2.0;
        base.motion = Vec3::new(
            -(angle * PI / 180.0).sin() * SPAWN_DRIFT,
            SPAWN_LIFT,
            -(angle * PI / 180.0).cos() * SPAWN_DRIFT,
        );
        PrimedTnt { base, fuse }
    }

    pub fn tick(&mut self, world_map: &World) -> Outcome {
        self.base.begin_tick();
        self.base.motion.y -= GRAVITY;
        let _ = self.base.r#move(world_map);
        self.base.motion.x *= DRAG;
        self.base.motion.y *= DRAG;
        self.base.motion.z *= DRAG;

        if self.base.on_ground {
            self.base.motion.x *= GROUND_FRICTION;
            self.base.motion.z *= GROUND_FRICTION;
            self.base.motion.y *= GROUND_BOUNCE;
        }

        let spent = self.fuse <= 0;
        self.fuse -= 1;
        if spent { Outcome::Exploded } else { Outcome::Burning }
    }

    pub fn center(&self, partial_ticks: f32) -> Vec3 {
        let pos = self.base.render_position(partial_ticks);
        Vec3::new(pos.x, pos.y + SIZE / 2.0, pos.z)
    }

    pub fn blast_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + SIZE / 2.0,
            self.base.position.z,
        )
    }

    pub fn smoke_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + SIZE / 2.0 + SMOKE_LIFT,
            self.base.position.z,
        )
    }

    pub fn flashing(&self) -> bool {
        (self.fuse / FLASH_PERIOD) & 1 == 0
    }

    fn fuse_left(&self, partial_ticks: f32) -> f32 {
        self.fuse as f32 - partial_ticks + 1.0
    }

    pub fn swell_scale(&self, partial_ticks: f32) -> f32 {
        let remaining = self.fuse_left(partial_ticks);
        if remaining >= SWELL_TICKS {
            return 1.0;
        }

        let mut swell = (1.0 - remaining / SWELL_TICKS).clamp(0.0, 1.0);
        swell *= swell;
        swell *= swell;
        1.0 + swell * SWELL_SCALE
    }

    pub fn flash_whitening(&self, partial_ticks: f32) -> f32 {
        if !self.flashing() {
            return 0.0;
        }
        ((1.0 - self.fuse_left(partial_ticks) / FLASH_FADE_TICKS) * FLASH_ALPHA).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::tnt;
    use crate::shim::world::testing::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_primed_stick_of_tnt_hops_upward_off_the_block_it_was_lit_in() {
        let _w = flat_world(0);
        let mut rand = JavaRandom::new(0);

        let lit = PrimedTnt::spawn_in_block(BlockPos::new(8, 5, 8), tnt::FUSE_TICKS, &mut rand);
        approx(0.2, lit.base.motion.y, 1.0e-9);
        assert!(lit.base.motion.x.abs() <= 0.02);
        assert!(lit.base.motion.z.abs() <= 0.02);
        approx(8.5, lit.base.position.x, 1.0e-9);
        approx(5.01, lit.base.position.y, 1.0e-9);
    }

    #[test]
    fn the_fuse_burns_for_eighty_ticks_before_the_blast() {
        let w = flat_world(0);
        let mut rand = JavaRandom::new(0);

        let mut lit = PrimedTnt::spawn_in_block(BlockPos::new(8, 50, 8), tnt::FUSE_TICKS, &mut rand);
        for _ in 0..tnt::FUSE_TICKS {
            assert_eq!(Outcome::Burning, lit.tick(&w));
        }
        assert_eq!(Outcome::Exploded, lit.tick(&w));
    }
}
