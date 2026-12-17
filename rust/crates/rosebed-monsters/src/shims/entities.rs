//! PORT-STUB: minimal stand-in for `src/game/Entities.zig`.
//!
//! Only the entry points the four monster files call exist here; the real
//! entity list, mob management and particle simulation are not shimmed.
//! `rosebed-entities` is the real port of `Entities.zig`, but it depends on
//! this crate for the monster types, so it cannot be used here without a
//! dependency cycle.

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
        // PORT-STUB: the arrow entity belongs to the entity list, which is not
        // modelled here (see the module note). `rosebed-projectiles` has the
        // real `Arrow`, but nothing in this shim would own or tick it.
        Ok(())
    }

    pub fn record_blast(
        &mut self,
        _at: Vec3,
        _size: f32,
        _destroyed: &[rosebed_core::world::block_pos::BlockPos],
    ) {
        // PORT-STUB: exploded-block bookkeeping (destroyed-block lists,
        // dropped rubble) is part of the entity list, which is not modelled
        // here (see the module note).
    }
}
