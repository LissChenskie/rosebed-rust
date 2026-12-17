//! Port of `src/game/entity/FallingBlock.zig`.

use rosebed_block::block::Block;
use rosebed_core::math::Vec3;
use rosebed_entity::entity::Entity;
use rosebed_world::world::World;

pub struct FallingBlock {
    pub base: Entity,
    pub block_id: Block,
    pub fall_time: u32,
}

pub const SIZE: f64 = 0.98;

const GRAVITY: f64 = 0.04;
const DRAG: f64 = 0.98;
const GIVE_UP_AFTER_TICKS: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Falling,
    Landed,
    GaveUp,
}

impl FallingBlock {
    pub fn spawn(position: Vec3, block_id: Block) -> FallingBlock {
        let mut base = Entity::init(position, SIZE, SIZE);
        base.triggers_walking = false;
        FallingBlock {
            base,
            block_id,
            fall_time: 0,
        }
    }

    pub fn tick(&mut self, world_map: &World) -> Outcome {
        self.base.begin_tick();
        self.fall_time += 1;
        self.base.motion.y -= GRAVITY;

        let _ = self.base.r#move(world_map);

        self.base.motion.x *= DRAG;
        self.base.motion.y *= DRAG;
        self.base.motion.z *= DRAG;

        if self.base.on_ground {
            self.base.motion.x *= 0.7;
            self.base.motion.z *= 0.7;
            self.base.motion.y *= -0.5;
            return Outcome::Landed;
        }
        if self.fall_time > GIVE_UP_AFTER_TICKS {
            return Outcome::GaveUp;
        }
        Outcome::Falling
    }
}
