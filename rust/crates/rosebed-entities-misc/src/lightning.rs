//! Port of `src/game/entity/Lightning.zig`.

use rosebed_block::block::Block;
use rosebed_chunk::chunk::HEIGHT;
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_entity::entity::Entity;
use rosebed_world::behavior_shims::block_update;
use rosebed_world::world::{Difficulty, World};

pub struct Lightning {
    pub base: Entity,
    pub seed: i64,
    pub life: i32,
    pub flashes_left: i32,
    pub next_flash: i32,
    pub dead: bool,
}

pub const SIZE: f64 = 0.0;
pub const FIRST_FLASH: i32 = 2;
pub const STRIKE_REACH: f64 = 3.0;
pub const STRIKE_LIFT: f64 = 6.0;
pub const FIRE_DAMAGE: i32 = 5;
pub const BURN_TICKS: i32 = 300;
pub const SCATTER_FIRES: usize = 4;
pub const FLASH_SPAN: i32 = 10;
pub const MAX_EXTRA_FLASHES: i32 = 3;
pub const THUNDER_VOLUME: f32 = 10000.0;
pub const CRACK_VOLUME: f32 = 2.0;

impl Lightning {
    pub fn strike(at: Vec3, rand: &mut JavaRandom) -> Lightning {
        Lightning {
            base: Entity::init(at, SIZE, SIZE),
            seed: rand.next_long(),
            life: FIRST_FLASH,
            flashes_left: rand.next_int_bound(MAX_EXTRA_FLASHES) + 1,
            next_flash: 0,
            dead: false,
        }
    }

    pub fn scorch(&self, world_map: &mut World, rand: &mut JavaRandom) {
        if !world_map.difficulty.at_least(Difficulty::Normal) {
            return;
        }

        let x = floor_double(self.base.position.x);
        let y = floor_double(self.base.position.y);
        let z = floor_double(self.base.position.z);
        light_fire(world_map, BlockPos::new(x, y, z));

        for _ in 0..SCATTER_FIRES {
            light_fire(
                world_map,
                BlockPos::new(
                    x + rand.next_int_bound(3) - 1,
                    y + rand.next_int_bound(3) - 1,
                    z + rand.next_int_bound(3) - 1,
                ),
            );
        }
    }

    pub fn tick(&mut self, rand: &mut JavaRandom) -> Step {
        let mut step = Step::default();

        if self.life == FIRST_FLASH {
            step.struck = true;
        }

        self.life -= 1;
        if self.life < 0 {
            if self.flashes_left == 0 {
                self.dead = true;
            } else if self.life < -self.next_flash {
                self.flashes_left -= 1;
                self.life = 1;
                self.seed = rand.next_long();
                self.next_flash = rand.next_int_bound(FLASH_SPAN);
                step.reflash = true;
            }
        }
        step
    }

    pub fn is_visible(&self) -> bool {
        self.life >= 0
    }

    pub fn bounding_box(&self) -> Aabb {
        Aabb::new(
            self.base.position.x - STRIKE_REACH,
            self.base.position.y - STRIKE_REACH,
            self.base.position.z - STRIKE_REACH,
            self.base.position.x + STRIKE_REACH,
            self.base.position.y + STRIKE_LIFT + STRIKE_REACH,
            self.base.position.z + STRIKE_REACH,
        )
    }
}

fn light_fire(world_map: &mut World, pos: BlockPos) {
    if pos.y < 0 || pos.y >= HEIGHT as i32 {
        return;
    }
    if world_map.get_block(pos) != Block::air {
        return;
    }
    if !block_update::can_place_at(world_map, pos, Block::fire) {
        return;
    }
    world_map.set_block_with_notify(pos, Block::fire);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub struck: bool,
    pub reflash: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bolt_flashes_once_then_a_few_more_times_before_it_dies() {
        let mut rand = JavaRandom::new(4);
        let mut bolt = Lightning::strike(Vec3::new(8.0, 70.0, 8.0), &mut rand);

        assert!(bolt.flashes_left >= 1 && bolt.flashes_left <= MAX_EXTRA_FLASHES);

        let first = bolt.tick(&mut rand);
        assert!(first.struck);
        assert!(!bolt.dead);

        let mut reflashes = 0usize;
        for _ in 0..200 {
            if bolt.dead {
                break;
            }
            if bolt.tick(&mut rand).reflash {
                reflashes += 1;
            }
        }
        assert!(bolt.dead);
        assert!(reflashes > 0);
    }
}
