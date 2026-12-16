// PORT-STUB: `src/game/entity/ItemEntity.zig` - only the initial state
// `PickupFx.spawn` freezes: the base entity and the item stack it carries.
#![allow(dead_code)]

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

use super::entity::Entity;
use super::inventory::ItemStack;

#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: ItemStack,
}

impl ItemEntity {
    pub const WIDTH: f64 = 0.25;
    pub const HEIGHT: f64 = 0.25;

    pub fn spawn(position: Vec3, stack: ItemStack, rand: &mut JavaRandom) -> ItemEntity {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.triggers_walking = false;
        base.motion = Vec3::new(
            rand.next_float() as f64 * 0.2 - 0.1,
            0.2,
            rand.next_float() as f64 * 0.2 - 0.1,
        );
        ItemEntity { base, stack }
    }
}
