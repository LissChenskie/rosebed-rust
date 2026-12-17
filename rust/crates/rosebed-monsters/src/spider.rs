//! Port of `src/game/entity/Spider.zig`.
//!
//! Ownership adaptations from Zig:
//! - `@fieldParentPtr` is gone. The interesting attack is [`SpiderBehavior`],
//!   a unit struct handed to [`Monster::update_action_state`]; the tests call
//!   [`Spider::attack`].
//! - `Animal.hurt` takes the death hook as an argument, so `dropFewItems` runs
//!   inline in [`Spider::hurt`].
//! - Allocators are gone: [`Spider::deinit`] only clears the path.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::{Animal, Attacker, PlayerView, Players, Spec};
use crate::shims::assets;
use crate::shims::entity;
use crate::shims::mob::{self, MobEntity};
use crate::shims::monster::{self, Monster, MonsterBehavior};
use crate::shims::world::{self, Item, World};
use rosebed_entity_nbt::entity_nbt;

pub const MAX_HEALTH: i32 = monster::MAX_HEALTH;

#[derive(Clone, Debug)]
pub struct Spider {
    pub animal: Animal,
    pub monster: Monster,
    pub pending_drops: u8,
}

pub const WIDTH: f64 = 1.4;
pub const HEIGHT: f64 = 0.9;
pub const MOVE_SPEED: f32 = 0.8;
pub const DEATH_MAX_ROTATION: f32 = 180.0;
pub const CALM_ODDS: i32 = 100;
pub const POUNCE_NEAR: f32 = 2.0;
pub const POUNCE_FAR: f32 = 6.0;
pub const POUNCE_ODDS: i32 = 10;
pub const POUNCE_LIFT: f64 = 0.4;
pub const MOUNTED_OFFSET: f64 = -0.5;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    move_speed: MOVE_SPEED,
    living_sound: Some(assets::sounds::mob::SPIDER),
    hurt_sound: Some(assets::sounds::mob::SPIDER),
    death_sound: Some(assets::sounds::mob::SPIDERDEATH),
    ..Spec::DEFAULT
};

impl Spider {
    fn init(position: Vec3) -> Spider {
        let mut spider = Spider {
            animal: Animal::spawn(position, SPEC),
            monster: Monster {
                needs_line_of_sight: false,
                ..Monster::default()
            },
            pending_drops: 0,
        };
        spider.animal.climbs_walls = true;
        spider.animal.mounted_offset = MOUNTED_OFFSET;
        spider.animal.base.triggers_walking = false;
        spider.animal.death_max_rotation = DEATH_MAX_ROTATION;
        spider.animal.path_weight = Monster::block_path_weight;
        spider
    }

    pub fn spawn(position: Vec3) -> Spider {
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
        self.monster.begin_tick();
        self.animal.tick_before_action(world_map, rand);

        if self.animal.health > 0 && self.animal.base.remote.is_none() {
            self.update_action_state(world_map, players, rand)?;
        }
        self.animal.tick_after_action(world_map, rand);
        Ok(())
    }

    /// The translated `monster.attack(...)` call.
    pub fn attack(
        &mut self,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    ) {
        let Spider {
            animal, monster, ..
        } = self;
        let mut behavior = SpiderBehavior;
        behavior.attack(monster, animal, world_map, view, distance, rand);
    }

    pub fn update_action_state(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        let hunts = Monster::brightness_of(world_map, &self.animal) < monster::BRIGHT_LIGHT;

        let Spider {
            animal, monster, ..
        } = self;
        let mut behavior = SpiderBehavior;
        monster.update_action_state(animal, world_map, players, rand, hunts, &mut behavior);
        Ok(())
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        let Spider {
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

    pub fn eye_glow(&self, world_map: &World) -> f32 {
        (1.0 - Monster::brightness_of(world_map, &self.animal)) * 0.5
    }

    pub fn to_record(&self) -> entity_nbt::Spider {
        entity_nbt::Spider {
            living: self.animal.to_record(),
        }
    }

    pub fn from_record(record: entity_nbt::Spider) -> Spider {
        let mut spider = Self::init(record.living.position);
        spider.animal.restore(record.living);
        spider
    }
}

fn attack_entity(
    monster: &mut Monster,
    animal: &mut Animal,
    world_map: &World,
    view: PlayerView,
    distance: f32,
    rand: &mut JavaRandom,
) {
    if Monster::brightness_of(world_map, animal) > monster::BRIGHT_LIGHT
        && rand.next_int_bound(CALM_ODDS) == 0
    {
        monster.target = None;
        return;
    }

    if distance > POUNCE_NEAR && distance < POUNCE_FAR && rand.next_int_bound(POUNCE_ODDS) == 0 {
        if !animal.base.on_ground {
            return;
        }

        let dx = view.position.x - animal.base.position.x;
        let dz = view.position.z - animal.base.position.z;
        let flat: f64 = util::sqrt_f(dx * dx + dz * dz) as f64;

        animal.base.motion.x = dx / flat * 0.5 * 0.8 + animal.base.motion.x * 0.2;
        animal.base.motion.z = dz / flat * 0.5 * 0.8 + animal.base.motion.z * 0.2;
        animal.base.motion.y = POUNCE_LIFT;
        return;
    }

    monster.strike(animal, view, distance);
}

struct SpiderBehavior;

impl MonsterBehavior for SpiderBehavior {
    fn attack(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    ) {
        attack_entity(monster, animal, world_map, view, distance, rand);
    }
}

pub const WIRE_ID: u8 = 52;

pub const MOB_TYPE: mob::Type =
    mob::Type::of::<Spider>(entity_nbt::spider_id, Some(WIRE_ID), true, true);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(&self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(Item::string),
            count: 1,
            meta: 0,
        }
    }
}

impl MobEntity for Spider {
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
        Spider::tick(self, world_map, players, rand)
    }

    fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        Spider::hurt(self, world_map, amount, source, rand)
    }

    fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Spider::can_spawn_here(self, world_map, rand)
    }

    fn take_drops(&mut self) -> Option<mob::Drops> {
        let drops = self.take_drops()?;
        Some(mob::Drops {
            count: drops.count,
            stack: drops.stack(),
        })
    }

    fn store(&self) -> world::nbt::Tag {
        entity_nbt::store_spider(&self.to_record())
    }

    fn after_tick(&mut self, mut context: mob::Tick<'_>) -> Result<(), ()> {
        self.monster.deliver_attack(&mut self.animal, &mut context);
        Ok(())
    }

    fn spawn_at(position: Vec3, _rand: &mut JavaRandom) -> Spider {
        Spider::spawn(position)
    }

    fn load_from(compound: &world::nbt::Compound) -> Option<Spider> {
        entity_nbt::load_spider(compound).map(Spider::from_record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::item::IdExt;
    use rosebed_block::block::Block;
    use rosebed_chunk::chunk::WIDTH as CHUNK_WIDTH;

    const WALL_PUSH: f64 = 0.5;

    fn dark_world() -> World {
        let mut w = World::new();
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..CHUNK_WIDTH {
                    for z in 0..CHUNK_WIDTH {
                        chunk.set_block(x as u32, 0, z as u32, Block::stone);
                    }
                }
            }
        }
        w
    }

    fn light_up(w: &mut World) {
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                let chunk = w.get_chunk_mut(chunk_x, chunk_z).unwrap();
                for x in 0..CHUNK_WIDTH {
                    for z in 0..CHUNK_WIDTH {
                        for y in 1..=4usize {
                            chunk.set_sky_light(x as u32, y as u32, z as u32, 15);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_spider_hunts_in_the_dark_and_leaves_the_player_alone_in_the_light() {
        let mut world = dark_world();

        let mut rand = JavaRandom::new(4);
        let mut spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        spider.animal.base.on_ground = true;

        let player = PlayerView {
            id: 1,
            position: Vec3::new(14.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        for _ in 0..20 {
            spider
                .tick(&world, Players::one(&player), &mut rand)
                .unwrap();
        }
        assert_eq!(Some(1), spider.monster.target);

        let mut daylit = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        daylit.animal.base.on_ground = true;
        light_up(&mut world);

        for _ in 0..40 {
            daylit
                .tick(&world, Players::one(&player), &mut rand)
                .unwrap();
        }
        assert!(daylit.monster.target.is_none());
    }

    #[test]
    fn a_spider_sees_the_player_through_a_wall_unlike_every_other_monster() {
        let mut world = dark_world();

        let spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        let zombie = Monster::default();

        let player = PlayerView {
            id: 1,
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let players = Players::one(&player);

        for y in 1..=4 {
            world.set_block(
                rosebed_core::world::block_pos::BlockPos::new(10, y, 8),
                Block::stone,
            );
        }

        assert_eq!(
            Some(1),
            spider
                .monster
                .find_player_to_attack(&spider.animal, &world, players, true)
        );
        assert!(
            zombie
                .find_player_to_attack(&spider.animal, &world, players, true)
                .is_none()
        );
    }

    #[test]
    fn a_spider_in_the_light_sometimes_gives_up_on_the_player_it_was_chasing() {
        let mut world = dark_world();
        light_up(&mut world);

        let player = PlayerView {
            id: 1,
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        let mut gave_up = false;
        for seed in 0..400 {
            let mut rand = JavaRandom::new(seed);
            let mut spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
            spider.monster.target = Some(1);

            spider.attack(&world, player, 1.0, &mut rand);
            if spider.monster.target.is_none() {
                gave_up = true;
            }
        }

        assert!(gave_up);
    }

    #[test]
    fn a_spider_out_of_reach_pounces_rather_than_biting() {
        let world = dark_world();

        let mut spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        spider.animal.base.on_ground = true;

        let player = PlayerView {
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        let mut leapt = false;
        for seed in 0..200 {
            let mut rand = JavaRandom::new(seed);
            spider.animal.base.motion = Vec3::ZERO;
            spider.attack(&world, player, 4.0, &mut rand);
            if spider.animal.base.motion.y > 0.0 {
                leapt = true;
                assert!(spider.animal.base.motion.x > 0.0);
                assert!((spider.animal.base.motion.y - POUNCE_LIFT).abs() < 1.0e-9);
            }
        }

        assert!(leapt);
        assert!(!spider.monster.pending_attack);
    }

    #[test]
    fn a_spider_standing_on_the_player_bites_instead_of_pouncing() {
        let world = dark_world();

        let mut rand = JavaRandom::new(0);
        let mut spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(9.0, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        spider.attack(&world, player, 1.0, &mut rand);

        assert!(spider.monster.pending_attack);
        assert_eq!(monster::ATTACK_COOLDOWN, spider.monster.attack_time);
    }

    #[test]
    fn a_spider_walks_up_a_wall_it_has_run_into() {
        let mut world = dark_world();

        for wall_y in 1..=4 {
            for wall_z in 6..=11 {
                world.set_block(
                    rosebed_core::world::block_pos::BlockPos::new(10, wall_y, wall_z),
                    Block::stone,
                );
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        spider.animal.base.on_ground = true;

        let started = spider.animal.base.position.y;
        let mut climbed = false;
        for _ in 0..40 {
            spider.animal.base.motion.x = WALL_PUSH;
            spider.tick(&world, Players::default(), &mut rand).unwrap();
            if spider.animal.base.blocked_horizontally {
                assert!(spider.animal.is_on_ladder(&world));
                climbed = true;
            }
        }

        assert!(climbed);
        assert!(spider.animal.base.position.y > started);
    }

    #[test]
    fn a_mob_that_does_not_climb_is_unaffected_by_running_into_a_wall() {
        let world = dark_world();

        let mut animal = Animal::spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
                ..Spec::default()
            },
        );
        animal.base.blocked_horizontally = true;

        assert!(!animal.is_on_ladder(&world));
    }

    #[test]
    fn a_dying_spider_drops_nought_to_two_string() {
        let world = World::new();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut spider = Spider::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = spider.hurt(&world, MAX_HEALTH, None, &mut rand);
            assert!(!spider.animal.is_alive());

            if let Some(drops) = spider.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(Item::string, drops.stack().id.item());
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(spider.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
    }

    #[test]
    fn the_spiders_eyes_glow_brightest_in_the_dark() {
        let mut world = dark_world();

        let spider = Spider::spawn(Vec3::new(8.5, 1.0, 8.5));
        let in_the_dark = spider.eye_glow(&world);

        light_up(&mut world);
        let in_the_light = spider.eye_glow(&world);

        assert!(in_the_dark > in_the_light);
        assert!(in_the_dark <= 0.5 && in_the_light >= 0.0);
    }

    #[test]
    fn a_spider_keeps_its_wounds_across_a_record_round_trip() {
        let mut spider = Spider::spawn(Vec3::new(12.5, 64.0, -3.25));
        spider.animal.health = 13;
        spider.animal.yaw = 42.0;
        spider.animal.base.on_ground = true;

        let restored = Spider::from_record(spider.to_record());

        assert_eq!(13, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert!(restored.animal.climbs_walls);
        assert_eq!(DEATH_MAX_ROTATION, restored.animal.death_max_rotation);
        assert!((restored.animal.base.position.z - -3.25).abs() < 1.0e-9);
    }
}
