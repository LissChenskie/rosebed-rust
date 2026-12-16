//! PORT-STUB: minimal stand-in for `src/game/Entities.zig`.
//!
//! Only the entry points the four monster files call exist here; the real
//! entity list, mob management and particle simulation are not shimmed.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::Animal;

pub struct Mob {
    pub animal: Animal,
}

#[derive(Default)]
pub struct Particle;

#[derive(Default)]
pub struct Entities {
    pub mobs: Vec<Mob>,
    pub particles: Vec<Particle>,
}

impl Entities {
    pub fn loose(
        &mut self,
        _shot: crate::skeleton::Shot,
        _rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        // PORT-STUB: the arrow entity is not shimmed.
        Ok(())
    }

    pub fn record_blast(
        &mut self,
        _at: Vec3,
        _size: f32,
        _destroyed: &[rosebed_core::world::block_pos::BlockPos],
    ) {
        // PORT-STUB: exploded-block bookkeeping is not shimmed.
    }
}
