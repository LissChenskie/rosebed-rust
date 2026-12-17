// PORT-STUB (kept): `src/game/entity/ItemEntity.zig` - only the initial state
// `PickupFx.spawn` freezes: the base entity and the item stack it carries.
//
// `rosebed-entities-misc` ports the full ItemEntity, but it is built on its own
// reduced shim types (`rosebed_entities_misc::shim::entity::Entity`, which has
// no `remote` field, and `...::shim::block::Stack`, whose `Id` is block-only),
// not on `rosebed-entity`'s Entity or `rosebed-inventory`'s Stack. Adopting it
// here would need lossy conversions around exactly the types PickupFx exposes,
// and its world/physics shims would still not be `rosebed-world` /
// `rosebed-game-physics`. The two-field shape is also what `rosebed-entities`
// constructs when it hands a dropped item to `PickupFx`, so the rest of the
// ItemEntity state (age, health, fire, pickup delay, hover) cannot be added
// without breaking that caller.
#![allow(dead_code)]

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_entity::entity::Entity;
use rosebed_inventory::inventory::ItemStack;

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
        // `ItemEntity.spawn` also rolls the render hover angle
        // (`rand.nextDouble() * pi * 2`). PickupFx never draws it and the
        // snapshot has no field for it, but the draw stays so a shared
        // JavaRandom advances exactly as in the Zig original.
        let _hover = rand.next_double() * std::f64::consts::PI * 2.0;
        ItemEntity { base, stack }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block;
    use rosebed_inventory::inventory::Id;

    fn stone_stack() -> ItemStack {
        ItemStack {
            id: Id::Block(Block::stone),
            count: 1,
            meta: 0,
        }
    }

    #[test]
    fn spawn_consumes_the_motion_and_hover_draws_of_the_zig_item() {
        let mut actual = JavaRandom::new(7);
        let _ = ItemEntity::spawn(Vec3::ZERO, stone_stack(), &mut actual);

        let mut expected = JavaRandom::new(7);
        let _ = expected.next_float();
        let _ = expected.next_float();
        let _ = expected.next_double();

        assert_eq!(expected.next_float(), actual.next_float());
        assert_eq!(expected.next_int(), actual.next_int());
    }

    #[test]
    fn spawn_launches_the_item_from_rest_with_the_zig_motion() {
        let mut rand = JavaRandom::new(3);
        let mut reference = JavaRandom::new(3);
        let item = ItemEntity::spawn(Vec3::new(4.0, 5.0, 6.0), stone_stack(), &mut rand);

        assert_eq!(Vec3::new(4.0, 5.0, 6.0), item.base.position);
        assert_eq!(item.base.position, item.base.prev_position);
        assert!(!item.base.triggers_walking);
        assert_eq!(ItemEntity::WIDTH, item.base.width);
        assert_eq!(ItemEntity::HEIGHT, item.base.height);
        assert_eq!(
            Vec3::new(
                reference.next_float() as f64 * 0.2 - 0.1,
                0.2,
                reference.next_float() as f64 * 0.2 - 0.1,
            ),
            item.base.motion,
        );
    }
}
