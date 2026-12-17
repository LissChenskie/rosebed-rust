//! Port of `src/game/entity/ItemEntity.zig`.

use std::f64::consts::PI;

use rosebed_block::block::{Block, Id, Material, Stack};
use rosebed_core::math::Vec3;
use rosebed_core::math::util::floor_double;
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_entity::entity::{step_fire_contact, Entity, FireContact};
use rosebed_entity_nbt::entity_nbt;
use rosebed_game_physics::physics;
use rosebed_world::assets_shim::sounds::random;
use rosebed_world::world::World;

pub struct ItemEntity {
    pub base: Entity,
    pub stack: Stack,
    pub age: u32,
    pub health: i32,
    pub fire: i32,
    pub pickup_delay: u16,
    pub hover: f32,
}

pub const WIDTH: f64 = 0.25;
pub const HEIGHT: f64 = 0.25;

const GRAVITY: f64 = 0.04;
const VERTICAL_DRAG: f64 = 0.98;
const AIR_FRICTION: f32 = 0.98;
const DESPAWN_AGE: u32 = 6000;
pub const MAX_HEALTH: i32 = 5;
const CACTUS_DAMAGE: i32 = 1;
const BURN_DAMAGE: i32 = 1;
const LAVA_DAMAGE: i32 = 4;
const LAVA_FIRE_TICKS: i32 = 600;
const FIRE_RESISTANCE: i32 = 1;
const EXTINGUISH_VOLUME: f32 = 0.7;
const EXTINGUISH_PITCH_BASE: f32 = 1.6;
const LAVA_LIFT: f64 = 0.2;
const LAVA_SCATTER: f64 = 0.2;
const LAVA_FIZZ_VOLUME: f32 = 0.4;
const LAVA_FIZZ_PITCH_BASE: f32 = 2.0;

impl ItemEntity {
    pub fn spawn(position: Vec3, stack: Stack, rand: &mut JavaRandom) -> ItemEntity {
        let mut base = Entity::init(position, WIDTH, HEIGHT);
        base.triggers_walking = false;
        base.motion = Vec3::new(
            rand.next_float() as f64 * 0.2 - 0.1,
            0.2,
            rand.next_float() as f64 * 0.2 - 0.1,
        );
        ItemEntity {
            base,
            stack,
            age: 0,
            health: MAX_HEALTH,
            fire: 0,
            pickup_delay: 10,
            hover: (rand.next_double() * PI * 2.0) as f32,
        }
    }

    pub fn tick(&mut self, world_map: &World, rand: &mut JavaRandom) {
        self.base.begin_tick();
        self.update_fire(world_map);
        if self.pickup_delay > 0 {
            self.pickup_delay -= 1;
        }

        self.base.motion.y -= GRAVITY;
        if world_map
            .get_block(BlockPos::new(
                floor_double(self.base.position.x),
                floor_double(self.base.position.y + HEIGHT / 2.0),
                floor_double(self.base.position.z),
            ))
            .material()
            == Material::Lava
        {
            self.base.motion.y = LAVA_LIFT;
            self.base.motion.x =
                (rand.next_float() as f64 - rand.next_float() as f64) * LAVA_SCATTER;
            self.base.motion.z =
                (rand.next_float() as f64 - rand.next_float() as f64) * LAVA_SCATTER;
            world_map.play_sound_effect(
                self.base.position,
                random::fizz,
                LAVA_FIZZ_VOLUME,
                LAVA_FIZZ_PITCH_BASE + rand.next_float() * 0.4,
            );
        }
        let _ = self.base.r#move(world_map);
        if physics::touches_block(world_map, self.base.bounding_box(), Block::cactus) {
            self.health -= CACTUS_DAMAGE;
        }
        self.hurt_in_fire(world_map, rand);

        let friction: f32 = if self.base.on_ground {
            physics::ground_friction(
                world_map,
                self.base.bounding_box(),
                self.base.position.x,
                self.base.position.z,
                AIR_FRICTION,
            )
        } else {
            AIR_FRICTION
        };
        self.base.motion.x *= friction as f64;
        self.base.motion.z *= friction as f64;
        self.base.motion.y *= VERTICAL_DRAG;
        if self.base.on_ground {
            self.base.motion.y *= -0.5;
        }

        self.age += 1;
    }

    fn update_fire(&mut self, world_map: &World) {
        if self.fire > 0 {
            if self.fire % 20 == 0 {
                self.health -= BURN_DAMAGE;
            }
            self.fire -= 1;
        }

        if physics::is_in_lava(world_map, self.base.bounding_box()) {
            self.health -= LAVA_DAMAGE;
            self.fire = LAVA_FIRE_TICKS;
        }
    }

    fn is_wet(&self, world_map: &World) -> bool {
        if self.base.in_water {
            return true;
        }
        world_map.can_block_be_rained_on(BlockPos::new(
            floor_double(self.base.position.x),
            floor_double(self.base.position.y),
            floor_double(self.base.position.z),
        ))
    }

    fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning {
            self.health -= BURN_DAMAGE;
        }

        // The wet check is pulled out of the argument list because Rust
        // cannot borrow `self.fire` mutably and `self` immutably at once.
        let wet = self.is_wet(world_map);
        if step_fire_contact(&mut self.fire, FIRE_RESISTANCE, burning, wet) == FireContact::Sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                random::fizz,
                EXTINGUISH_VOLUME,
                EXTINGUISH_PITCH_BASE + (rand.next_float() - rand.next_float()) * 0.4,
            );
        }
    }

    pub fn is_expired(&self) -> bool {
        self.age >= DESPAWN_AGE
    }

    pub fn is_destroyed(&self) -> bool {
        self.health <= 0
    }

    pub fn can_pick_up(&self) -> bool {
        self.pickup_delay == 0
    }

    pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
        ((rand.next_float() - rand.next_float()) * 0.7 + 1.0) * 2.0
    }

    pub fn to_record(&self) -> entity_nbt::Item {
        entity_nbt::Item {
            base: entity_nbt::Base {
                position: Vec3::new(
                    self.base.position.x,
                    self.base.position.y + self.base.y_size,
                    self.base.position.z,
                ),
                motion: self.base.motion,
                fire: i16::try_from(self.fire).expect("entity fire fits i16"),
                on_ground: self.base.on_ground,
                ..entity_nbt::Base::default()
            },
            stack: entity_nbt::Stack {
                id: entity_nbt::Id::from_numeric(self.stack.id.numeric()),
                count: self.stack.count,
                meta: self.stack.meta,
            },
            health: i16::try_from(self.health).expect("item health fits i16"),
            age: i16::try_from(self.age).expect("item age fits i16"),
        }
    }

    pub fn from_record(record: entity_nbt::Item) -> ItemEntity {
        let mut item = ItemEntity {
            base: Entity::init(record.base.position, WIDTH, HEIGHT),
            stack: Stack {
                id: Id::from_numeric(record.stack.id.numeric()),
                count: record.stack.count,
                meta: record.stack.meta,
            },
            age: record.age.max(0) as u32,
            health: record.health as i32,
            fire: record.base.fire as i32,
            pickup_delay: 10,
            hover: 0.0,
        };
        item.base.triggers_walking = false;
        item.base.motion = record.base.motion;
        item.base.on_ground = record.base.on_ground;
        item
    }
}

pub const PICKUP_VOLUME: f32 = 0.2;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::flat_world;
    use rosebed_chunk::chunk::WIDTH;

    fn stone_stack() -> Stack {
        Stack {
            id: Id::Block(Block::stone),
            count: 1,
            meta: 0,
        }
    }

    #[test]
    fn an_item_lying_on_a_cactus_is_whittled_away_and_destroyed() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::cactus);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(
            Vec3::new(8.5, 2.0 - 1.0 / 16.0, 8.5),
            stone_stack(),
            &mut rand,
        );
        item.base.motion = Vec3::new(0.0, 0.0, 0.0);

        for _ in 0..MAX_HEALTH {
            assert!(!item.is_destroyed());
            item.tick(&w, &mut rand);
        }
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_dropped_in_lava_is_scalded_and_burns_up_on_the_spot() {
        let mut w = flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 1, z as u32, Block::stationary_lava);
                }
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.5, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::new(0.0, 0.0, 0.0);

        item.tick(&w, &mut rand);
        assert_eq!(LAVA_FIRE_TICKS + 1, item.fire);
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_lying_in_a_fire_block_is_whittled_away_a_point_a_tick() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::fire);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.0, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::new(0.0, 0.0, 0.0);

        for _ in 0..MAX_HEALTH {
            assert!(!item.is_destroyed());
            item.tick(&w, &mut rand);
        }
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_well_clear_of_any_flame_takes_no_damage_and_settles_below_zero_fire() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.0, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::new(0.0, 0.0, 0.0);

        item.tick(&w, &mut rand);
        assert_eq!(MAX_HEALTH, item.health);
        assert_eq!(-FIRE_RESISTANCE, item.fire);
    }
}
