//! Port of `src/game/entity/Zombie.zig`.
//!
//! Ownership adaptations from Zig:
//! - `@fieldParentPtr` is gone. The action state builds a [`ZombieBehavior`]
//!   (the plain melee [`StrikeBehavior`]) and hands it to
//!   [`Monster::update_action_state`].
//! - `Animal.hurt` takes the death hook as an argument, so `dropFewItems` runs
//!   inline in [`Zombie::hurt`].
//! - Allocators are gone: [`Zombie::deinit`] only clears the path.
//!
//! `burnInDaylight` stays a `Zombie` associated function because Skeleton.zig
//! imports it as `Zombie.burnInDaylight`.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::{Animal, Attacker, Players, Spec};
use crate::shims::assets;
use crate::shims::entity;
use crate::shims::mob::{self, MobEntity};
use crate::shims::monster::{self, Monster, StrikeBehavior};
use crate::shims::world::{self, Item, World};
use rosebed_entity_nbt::entity_nbt;

pub const MAX_HEALTH: i32 = monster::MAX_HEALTH;

#[derive(Clone, Debug)]
pub struct Zombie {
    pub animal: Animal,
    pub monster: Monster,
    pub ticks_existed: i32,
    pub pending_drops: u8,
}

pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const MOVE_SPEED: f32 = 0.5;
pub const ATTACK_STRENGTH: i32 = 5;
pub const DAYLIGHT_FIRE_TICKS: i32 = 300;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    move_speed: MOVE_SPEED,
    living_sound: Some(assets::sounds::mob::ZOMBIE),
    hurt_sound: Some(assets::sounds::mob::ZOMBIEHURT),
    death_sound: Some(assets::sounds::mob::ZOMBIEDEATH),
    ..Spec::DEFAULT
};

impl Zombie {
    fn init(position: Vec3) -> Zombie {
        let mut zombie = Zombie {
            animal: Animal::spawn(position, SPEC),
            monster: Monster {
                attack_strength: ATTACK_STRENGTH,
                ..Monster::default()
            },
            ticks_existed: 0,
            pending_drops: 0,
        };
        zombie.animal.path_weight = Monster::block_path_weight;
        zombie
    }

    pub fn spawn(position: Vec3) -> Zombie {
        Self::init(position)
    }

    pub fn deinit(&mut self) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        self.ticks_existed += 1;
        self.monster.begin_tick();
        self.animal.tick_before_action(world_map, rand);

        if self.animal.health > 0 && self.animal.base.remote.is_none() {
            self.update_action_state(world_map, players, rand)?;
        }
        self.animal.tick_after_action(world_map, rand);
        Ok(())
    }

    pub fn burn_in_daylight(animal: &mut Animal, world_map: &World, rand: &mut JavaRandom) {
        if !world_map.is_daytime() {
            return;
        }

        let brightness = Monster::brightness_of(world_map, animal);
        if brightness <= monster::BRIGHT_LIGHT {
            return;
        }

        let at = animal.base.position;
        if !world_map.can_block_see_the_sky(BlockPos::new(
            util::floor_double(at.x),
            util::floor_double(at.y),
            util::floor_double(at.z),
        )) {
            return;
        }

        if rand.next_float() * 30.0 >= (brightness - 0.4) * 2.0 {
            return;
        }
        animal.fire = DAYLIGHT_FIRE_TICKS;
    }

    pub fn update_action_state(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        Self::burn_in_daylight(&mut self.animal, world_map, rand);

        let Zombie {
            animal, monster, ..
        } = self;
        let mut behavior = StrikeBehavior;
        monster.update_action_state(animal, world_map, players, rand, true, &mut behavior);
        Ok(())
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        let Zombie {
            animal,
            monster,
            pending_drops,
            ..
        } = self;
        let hurt = animal.hurt(world_map, amount, source, rand, |_, rand| {
            // `dropFewItems`.
            *pending_drops = rand.next_int_bound(3) as u8;
        });
        if !hurt {
            return false;
        }
        if let Some(from) = source {
            if from.player != entity::NO_ID {
                monster.target = Some(from.player);
            }
        }
        true
    }

    pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Monster::can_spawn_here(&self.animal, world_map, rand)
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops == 0 {
            return None;
        }
        let drops = Drops {
            count: self.pending_drops,
        };
        self.pending_drops = 0;
        Some(drops)
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn to_record(&self) -> entity_nbt::Zombie {
        entity_nbt::Zombie {
            living: self.animal.to_record(),
        }
    }

    pub fn from_record(record: entity_nbt::Zombie) -> Zombie {
        let mut zombie = Self::init(record.living.position);
        zombie.animal.restore(record.living);
        zombie
    }
}

pub const WIRE_ID: u8 = 54;

pub const MOB_TYPE: mob::Type =
    mob::Type::of::<Zombie>(entity_nbt::zombie_id, Some(WIRE_ID), true, true);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(&self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(Item::feather),
            count: 1,
            meta: 0,
        }
    }
}

impl MobEntity for Zombie {
    fn animal(&self) -> &Animal {
        &self.animal
    }

    fn animal_mut(&mut self) -> &mut Animal {
        &mut self.animal
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn tick(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        Zombie::tick(self, world_map, players, rand)
    }

    fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        Zombie::hurt(self, world_map, amount, source, rand)
    }

    fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Zombie::can_spawn_here(self, world_map, rand)
    }

    fn take_drops(&mut self) -> Option<mob::Drops> {
        let drops = self.take_drops()?;
        Some(mob::Drops {
            count: drops.count,
            stack: drops.stack(),
        })
    }

    fn store(&self) -> world::nbt::Tag {
        entity_nbt::store_zombie(&self.to_record())
    }

    fn after_tick(&mut self, mut context: mob::Tick<'_>) -> Result<(), ()> {
        self.monster.deliver_attack(&mut self.animal, &mut context);
        Ok(())
    }

    fn spawn_at(position: Vec3, _rand: &mut JavaRandom) -> Zombie {
        Zombie::spawn(position)
    }

    fn load_from(compound: &world::nbt::Compound) -> Option<Zombie> {
        entity_nbt::load_zombie(compound).map(Zombie::from_record)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::shims::item::IdExt;
    use crate::shims::testing;
    use crate::shims::world::SoundSink;
    use rosebed_chunk::chunk::WIDTH as CHUNK_WIDTH;

    #[test]
    fn a_zombie_needs_no_provocation_to_come_after_the_player() {
        let world = testing::stone_floor(None);

        let mut rand = JavaRandom::new(7);
        let mut zombie = Zombie::spawn(Vec3::new(8.5, 1.0, 8.5));
        zombie.animal.base.on_ground = true;

        let player = crate::shims::animal::PlayerView {
            id: 1,
            position: Vec3::new(20.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..Default::default()
        };

        let started = zombie.animal.distance_squared_to(player.position);
        for _ in 0..200 {
            zombie
                .tick(
                    &world,
                    crate::shims::animal::Players::one(&player),
                    &mut rand,
                )
                .unwrap();
        }

        assert_eq!(Some(1), zombie.monster.target);
        assert!(zombie.animal.distance_squared_to(player.position) < started);
    }

    #[test]
    fn a_zombie_under_an_open_sky_at_noon_catches_fire() {
        let mut world = testing::flat_world(1);
        world.set_time(1000);
        world.skylight_subtracted = world.calculate_skylight_subtracted(1.0);
        assert!(world.is_daytime());

        let chunk = world.get_chunk_mut(0, 0).unwrap();
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                for y in 1..=4usize {
                    chunk.set_sky_light(x as u32, y as u32, z as u32, 15);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        let mut zombie = Zombie::spawn(Vec3::new(8.5, 1.0, 8.5));

        let mut lit = false;
        for _ in 0..200 {
            Zombie::burn_in_daylight(&mut zombie.animal, &world, &mut rand);
            if zombie.animal.fire > 0 {
                lit = true;
            }
        }

        assert!(lit);
    }

    #[test]
    fn a_zombie_under_a_roof_never_catches_fire_however_bright_the_day() {
        let mut world = testing::flat_world(1);
        world.set_time(1000);
        world.skylight_subtracted = world.calculate_skylight_subtracted(1.0);

        let chunk = world.get_chunk_mut(0, 0).unwrap();
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                chunk.set_block(x as u32, 4, z as u32, rosebed_block::block::Block::stone);
            }
        }
        crate::shims::light::relight_chunk(&mut world, 0, 0);
        let chunk = world.get_chunk_mut(0, 0).unwrap();
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                for y in 1..=3usize {
                    chunk.set_block_light(x as u32, y as u32, z as u32, 15);
                }
            }
        }
        assert!(!world.can_block_see_the_sky(BlockPos::new(8, 1, 8)));

        let mut rand = JavaRandom::new(1);
        let mut zombie = Zombie::spawn(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..200 {
            Zombie::burn_in_daylight(&mut zombie.animal, &world, &mut rand);
            assert_eq!(0, zombie.animal.fire);
        }
    }

    #[test]
    fn a_zombie_at_night_is_left_alone_by_the_sun() {
        let mut world = testing::flat_world(1);
        world.set_time(18000);
        world.skylight_subtracted = world.calculate_skylight_subtracted(1.0);
        assert!(!world.is_daytime());

        let chunk = world.get_chunk_mut(0, 0).unwrap();
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                for y in 1..=4usize {
                    chunk.set_sky_light(x as u32, y as u32, z as u32, 15);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        let mut zombie = Zombie::spawn(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..200 {
            Zombie::burn_in_daylight(&mut zombie.animal, &world, &mut rand);
            assert_eq!(0, zombie.animal.fire);
        }
    }

    #[test]
    fn a_dying_zombie_drops_nought_to_two_feathers() {
        let world = World::new();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut zombie = Zombie::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = zombie.hurt(&world, MAX_HEALTH, None, &mut rand);
            assert!(!zombie.animal.is_alive());

            if let Some(drops) = zombie.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(Item::feather, drops.stack().id.item());
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(zombie.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
    }

    #[derive(Default)]
    struct HurtSounds {
        keys: [&'static str; 4],
        count: usize,
    }

    thread_local! {
        static HEARD: RefCell<Option<Rc<RefCell<HurtSounds>>>> = const { RefCell::new(None) };
    }

    fn record_hurt_sound(
        _context: *mut (),
        sound: assets::Sound,
        _at: Vec3,
        _volume: f32,
        _pitch: f32,
    ) {
        HEARD.with(|slot| {
            let Some(heard) = slot.borrow().clone() else {
                return;
            };
            let mut heard = heard.borrow_mut();
            if heard.count == heard.keys.len() {
                return;
            }
            let index = heard.count;
            heard.keys[index] = sound.key;
            heard.count += 1;
        });
    }

    fn ignore_record(_context: *mut (), _name: Option<&[u8]>, _pos: BlockPos) {}

    #[test]
    fn a_wounded_zombie_groans_a_dying_one_cries_out_and_a_shrugged_off_hit_is_silent() {
        let mut world = World::new();

        let heard = Rc::new(RefCell::new(HurtSounds::default()));
        HEARD.with(|slot| *slot.borrow_mut() = Some(heard.clone()));
        world.sound_sink = Some(SoundSink {
            context: std::ptr::null_mut(),
            play_sound: record_hurt_sound,
            play_record: ignore_record,
        });

        let mut rand = JavaRandom::new(0);
        let mut zombie = Zombie::spawn(Vec3::new(8.0, 1.0, 8.0));

        assert!(zombie.hurt(&world, 3, None, &mut rand));
        assert_eq!(1, heard.borrow().count);
        assert_eq!(assets::sounds::mob::ZOMBIEHURT.key, heard.borrow().keys[0]);

        assert!(zombie.hurt(&world, 4, None, &mut rand));
        assert_eq!(1, heard.borrow().count);

        zombie.animal.hurt_resistance = 0;
        assert!(zombie.hurt(&world, MAX_HEALTH, None, &mut rand));
        assert!(!zombie.animal.is_alive());
        assert_eq!(2, heard.borrow().count);
        assert_eq!(assets::sounds::mob::ZOMBIEDEATH.key, heard.borrow().keys[1]);
    }

    #[test]
    fn a_zombie_keeps_its_wounds_across_a_record_round_trip() {
        let mut zombie = Zombie::spawn(Vec3::new(12.5, 64.0, -3.25));
        zombie.animal.health = 14;
        zombie.animal.yaw = 42.0;
        zombie.animal.fire = 40;
        zombie.animal.base.on_ground = true;

        let restored = Zombie::from_record(zombie.to_record());

        assert_eq!(14, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert_eq!(40, restored.animal.fire);
        assert!(restored.animal.base.on_ground);
        assert!((restored.animal.base.position.z - -3.25).abs() < 1.0e-9);
    }
}
