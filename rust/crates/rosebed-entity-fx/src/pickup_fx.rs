//! Port of `src/game/entity/PickupFx.zig`.

use rosebed_core::math::Vec3;

use crate::shims::item_entity::ItemEntity;
use crate::shims::player::Player;

#[derive(Clone, Debug)]
pub struct PickupFx {
    pub item: ItemEntity,
    pub age: u8,
}

pub const DURATION: u8 = 3;
pub const TARGET_OFFSET: f64 = -0.5;

pub fn spawn(item: ItemEntity) -> PickupFx {
    let mut frozen = item;
    frozen.base.prev_position = frozen.base.position;
    PickupFx { item: frozen, age: 0 }
}

impl PickupFx {
    pub fn tick(&mut self) {
        self.age += 1;
    }

    pub fn is_expired(&self) -> bool {
        self.age >= DURATION
    }

    pub fn swallowed(&self, player: &Player, partial_ticks: f32) -> ItemEntity {
        let linear = (self.age as f32 + partial_ticks) / DURATION as f32;
        let eased: f64 = (linear * linear) as f64;

        let from = self.item.base.position;
        let mouth = player.base.render_position(partial_ticks);
        let to = Vec3::new(
            mouth.x,
            mouth.y + Player::EYE_HEIGHT + TARGET_OFFSET - ItemEntity::HEIGHT / 2.0,
            mouth.z,
        );

        let mut drawn = self.item.clone();
        drawn.base.position = from.add(to.sub(from).scale(eased));
        drawn.base.prev_position = drawn.base.position;
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_core::world::java_random::JavaRandom;

    use crate::shims::inventory::{ItemId, ItemStack};
    use crate::shims::world::Block;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn test_item(position: Vec3) -> ItemEntity {
        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(
            position,
            ItemStack {
                id: ItemId::Block(Block::Stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        item.base.motion = Vec3::ZERO;
        item
    }

    #[test]
    fn the_swallowed_item_accelerates_towards_the_players_chest() {
        let player = Player::spawn(Vec3::new(8.0, 5.0, 8.0));
        let fx = spawn(test_item(Vec3::new(12.0, 5.0, 8.0)));

        let start = fx.swallowed(&player, 0.0).base.position;
        let middle = fx.swallowed(&player, 0.5).base.position;
        let landed = PickupFx {
            item: fx.item,
            age: DURATION,
        };
        let arrival = landed.swallowed(&player, 0.0).base.position;

        approx(12.0, start.x, 1.0e-9);
        assert!(middle.x > 11.5);
        approx(8.0, arrival.x, 1.0e-9);
        approx(
            5.0 + Player::EYE_HEIGHT + TARGET_OFFSET - ItemEntity::HEIGHT / 2.0,
            arrival.y,
            1.0e-9,
        );
    }
}
