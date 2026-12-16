//! PORT-STUB: minimal stand-in for `src/game/Player.zig`.

use rosebed_core::math::Vec3;

use crate::shims::entity::Entity;
use crate::shims::world::World;

#[derive(Clone, Debug)]
pub struct Player {
    pub base: Entity,
    pub health: i32,
}

impl Player {
    pub fn new(position: Vec3) -> Player {
        Player {
            base: Entity::init(position, 0.6, 1.8),
            health: 20,
        }
    }

    pub fn hurt_by_hostile(&mut self, _world_map: &World, amount: i32, _from: Vec3) {
        self.health -= amount;
    }

    pub fn hurt(&mut self, _world_map: &World, amount: i32) {
        self.health -= amount;
    }
}
