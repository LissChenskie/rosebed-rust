//! Port of `src/game/entity/Skeleton.zig`.
//!
//! Ownership adaptations from Zig:
//! - `@fieldParentPtr` is gone. The bow attack is [`SkeletonBehavior`], a
//!   struct borrowing `pending_shot`, handed to
//!   [`Monster::update_action_state`]; the tests call [`Skeleton::attack`].
//! - `Animal.hurt` takes the death hook as an argument, so `dropFewItems` runs
//!   inline in [`Skeleton::hurt`].
//! - Allocators are gone: [`Skeleton::deinit`] only clears the path.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::{Animal, Attacker, PlayerView, Players, Spec};
use crate::shims::assets;
use crate::shims::entity;
use crate::shims::mob::{self, MobEntity};
use crate::shims::monster::{self, Monster, MonsterBehavior};
use crate::shims::world::{self, Item, World};
use crate::zombie::Zombie;
use rosebed_entity_nbt::entity_nbt;

pub const MAX_HEALTH: i32 = monster::MAX_HEALTH;

#[derive(Clone, Debug)]
pub struct Skeleton {
    pub animal: Animal,
    pub monster: Monster,
    pub ticks_existed: i32,
    pub pending_shot: Option<Shot>,
    pub pending_arrows: u8,
    pub pending_bones: u8,
}

pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const BOW_RANGE: f32 = 10.0;
pub const DRAW_TICKS: i32 = 30;
pub const ARROW_LIFT: f64 = 1.4;
pub const ARROW_DROP: f64 = 0.1;
pub const ARROW_HAND_OFFSET: f32 = 0.16;
pub const AIM_DROP: f64 = 0.2;
pub const AIM_LOB: f32 = 0.2;
pub const ARROW_SPEED: f32 = 0.6;
pub const ARROW_SPREAD: f32 = 12.0;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    living_sound: Some(assets::sounds::mob::SKELETON),
    hurt_sound: Some(assets::sounds::mob::SKELETONHURT),
    death_sound: Some(assets::sounds::mob::SKELETONHURT),
    ..Spec::DEFAULT
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub owner: entity::Id,
    pub from: Vec3,
    pub toward: Vec3,
}

impl Skeleton {
    fn init(position: Vec3) -> Skeleton {
        let mut skeleton = Skeleton {
            animal: Animal::spawn(position, SPEC),
            monster: Monster::default(),
            ticks_existed: 0,
            pending_shot: None,
            pending_arrows: 0,
            pending_bones: 0,
        };
        skeleton.animal.path_weight = Monster::block_path_weight;
        skeleton
    }

    pub fn spawn(position: Vec3) -> Skeleton {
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

    /// The translated `monster.attack(...)` call.
    pub fn attack(
        &mut self,
        _world_map: &World,
        view: PlayerView,
        distance: f32,
        _rand: &mut JavaRandom,
    ) {
        attack_entity(
            &mut self.monster,
            &mut self.animal,
            &mut self.pending_shot,
            view,
            distance,
        );
    }

    pub fn update_action_state(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        Zombie::burn_in_daylight(&mut self.animal, world_map, rand);

        let Skeleton {
            animal,
            monster,
            pending_shot,
            ..
        } = self;
        let mut behavior = SkeletonBehavior { pending_shot };
        monster.update_action_state(animal, world_map, players, rand, true, &mut behavior);
        Ok(())
    }

    pub fn take_shot(&mut self) -> Option<Shot> {
        self.pending_shot.take()
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        let Skeleton {
            animal,
            monster,
            pending_arrows,
            pending_bones,
            ..
        } = self;
        let hurt = animal.hurt(world_map, amount, source, rand, |_, rand| {
            // `dropFewItems`.
            *pending_arrows = rand.next_int_bound(3) as u8;
            *pending_bones = rand.next_int_bound(3) as u8;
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
        if self.pending_arrows > 0 {
            let drops = Drops {
                count: self.pending_arrows,
                id: Item::Arrow,
            };
            self.pending_arrows = 0;
            return Some(drops);
        }
        if self.pending_bones > 0 {
            let drops = Drops {
                count: self.pending_bones,
                id: Item::Bone,
            };
            self.pending_bones = 0;
            return Some(drops);
        }
        None
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn to_record(&self) -> entity_nbt::Skeleton {
        entity_nbt::Skeleton {
            living: self.animal.to_record(),
        }
    }

    pub fn from_record(record: entity_nbt::Skeleton) -> Skeleton {
        let mut skeleton = Self::init(record.living.position);
        skeleton.animal.restore(record.living);
        skeleton
    }
}

fn attack_entity(
    monster: &mut Monster,
    animal: &mut Animal,
    pending_shot: &mut Option<Shot>,
    view: PlayerView,
    distance: f32,
) {
    if distance >= BOW_RANGE {
        return;
    }

    let dx = view.position.x - animal.base.position.x;
    let dz = view.position.z - animal.base.position.z;

    if monster.attack_time == 0 {
        let yaw_radians = animal.yaw / 180.0 * std::f32::consts::PI;
        let from = Vec3::new(
            animal.base.position.x - (util::cos(yaw_radians) * ARROW_HAND_OFFSET) as f64,
            animal.base.position.y + animal.eye_height() - ARROW_DROP + ARROW_LIFT,
            animal.base.position.z - (util::sin(yaw_radians) * ARROW_HAND_OFFSET) as f64,
        );

        let dy = view.position.y + view.eye_height - AIM_DROP - from.y;
        let lob: f64 = (util::sqrt_f(dx * dx + dz * dz) * AIM_LOB) as f64;

        *pending_shot = Some(Shot {
            owner: animal.base.id,
            from,
            toward: Vec3::new(dx, dy + lob, dz),
        });
        monster.attack_time = DRAW_TICKS;
    }

    animal.yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
    monster.has_attacked = true;
}

struct SkeletonBehavior<'a> {
    pending_shot: &'a mut Option<Shot>,
}

impl MonsterBehavior for SkeletonBehavior<'_> {
    fn attack(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        _world_map: &World,
        view: PlayerView,
        distance: f32,
        _rand: &mut JavaRandom,
    ) {
        attack_entity(monster, animal, self.pending_shot, view, distance);
    }
}

pub const WIRE_ID: u8 = 51;

pub const MOB_TYPE: mob::Type =
    mob::Type::of::<Skeleton>(entity_nbt::skeleton_id, Some(WIRE_ID), true, true);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub id: Item,
}

impl Drops {
    pub fn stack(&self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(self.id),
            count: 1,
            meta: 0,
        }
    }
}

impl MobEntity for Skeleton {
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
        Skeleton::tick(self, world_map, players, rand)
    }

    fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        Skeleton::hurt(self, world_map, amount, source, rand)
    }

    fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Skeleton::can_spawn_here(self, world_map, rand)
    }

    fn take_drops(&mut self) -> Option<mob::Drops> {
        let drops = self.take_drops()?;
        Some(mob::Drops {
            count: drops.count,
            stack: drops.stack(),
        })
    }

    fn store(&self) -> world::nbt::Tag {
        entity_nbt::store_skeleton(&self.to_record())
    }

    fn after_tick(&mut self, context: mob::Tick<'_>) -> Result<(), ()> {
        let Some(shot) = self.take_shot() else {
            return Ok(());
        };
        context.entities.loose(shot, context.rand)
    }

    fn spawn_at(position: Vec3, _rand: &mut JavaRandom) -> Skeleton {
        Skeleton::spawn(position)
    }

    fn load_from(compound: &world::nbt::Compound) -> Option<Skeleton> {
        entity_nbt::load_skeleton(compound).map(Skeleton::from_record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::testing;
    use rosebed_chunk::chunk::WIDTH as CHUNK_WIDTH;

    #[test]
    fn a_skeleton_looses_an_arrow_at_a_player_inside_ten_blocks_then_draws_for_thirty_ticks() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut skeleton = Skeleton::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(14.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        skeleton.attack(&world, player, 12.0, &mut rand);
        assert!(skeleton.pending_shot.is_none());
        assert!(!skeleton.monster.has_attacked);

        skeleton.attack(&world, player, 6.0, &mut rand);
        assert!(skeleton.pending_shot.is_some());
        assert_eq!(DRAW_TICKS, skeleton.monster.attack_time);
        assert!(skeleton.monster.has_attacked);

        let _ = skeleton.take_shot();
        skeleton.attack(&world, player, 6.0, &mut rand);
        assert!(skeleton.pending_shot.is_none());
        assert!(skeleton.monster.has_attacked);
    }

    #[test]
    fn a_skeletons_arrow_leaves_above_its_head_and_leads_the_player_it_is_aimed_at() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut skeleton = Skeleton::spawn(Vec3::new(8.5, 64.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(14.5, 64.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        skeleton.attack(&world, player, 6.0, &mut rand);

        let shot = skeleton.take_shot().unwrap();
        assert!((shot.from.y - (64.0 + 1.53 - ARROW_DROP + ARROW_LIFT)).abs() < 1.0e-6);

        assert!((shot.toward.x - 6.0).abs() < 1.0e-6);
        assert!((shot.toward.z - 0.0).abs() < 1.0e-6);

        let flat: f64 = 6.0;
        let to_eyes = 64.0 + 1.62 - AIM_DROP - shot.from.y;
        assert!((shot.toward.y - (to_eyes + flat * AIM_LOB as f64)).abs() < 1.0e-6);
    }

    #[test]
    fn a_skeleton_turns_to_face_whatever_it_is_shooting() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut skeleton = Skeleton::spawn(Vec3::new(8.5, 1.0, 8.5));
        skeleton.animal.face_yaw(0.0);

        let behind = PlayerView {
            position: Vec3::new(8.5, 1.0, 2.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        skeleton.attack(&world, behind, 6.0, &mut rand);

        assert!((skeleton.animal.yaw.abs() - 180.0).abs() < 1.0e-4);
    }

    #[test]
    fn a_skeleton_that_spots_the_player_stands_off_and_shoots_rather_than_closing_in() {
        let mut world = testing::stone_floor(None);

        let mut rand = JavaRandom::new(7);
        let mut skeleton = Skeleton::spawn(Vec3::new(8.5, 1.0, 8.5));
        skeleton.animal.base.on_ground = true;

        let player = PlayerView {
            id: 1,
            position: Vec3::new(14.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        let mut shots: u32 = 0;
        for _ in 0..120 {
            skeleton
                .tick(&world, Players::one(&player), &mut rand)
                .unwrap();
            if skeleton.take_shot().is_some() {
                shots += 1;
            }
        }
        // The world is only read through `&World` here; the binding stays
        // mutable to mirror the Zig `var w`.
        let _ = &mut world;

        assert_eq!(Some(1), skeleton.monster.target);
        assert!((3..=5).contains(&shots));
    }

    #[test]
    fn a_dying_skeleton_leaves_both_arrows_and_bones() {
        let world = World::new();
        let mut seen_arrows = false;
        let mut seen_bones = false;
        let mut seen_empty = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut skeleton = Skeleton::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = skeleton.hurt(&world, MAX_HEALTH, None, &mut rand);
            assert!(!skeleton.animal.is_alive());

            let mut arrows: u8 = 0;
            let mut bones: u8 = 0;
            while let Some(drops) = skeleton.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                match drops.id {
                    Item::Arrow => arrows += drops.count,
                    Item::Bone => bones += drops.count,
                    other => panic!("unexpected drop {other:?}"),
                }
            }

            if arrows > 0 {
                seen_arrows = true;
            }
            if bones > 0 {
                seen_bones = true;
            }
            if arrows == 0 && bones == 0 {
                seen_empty = true;
            }
        }

        assert!(seen_arrows);
        assert!(seen_bones);
        assert!(seen_empty);
    }

    #[test]
    fn a_skeleton_keeps_its_wounds_across_a_record_round_trip() {
        let mut skeleton = Skeleton::spawn(Vec3::new(12.5, 64.0, -3.25));
        skeleton.animal.health = 9;
        skeleton.animal.yaw = 42.0;
        skeleton.animal.base.on_ground = true;

        let restored = Skeleton::from_record(skeleton.to_record());

        assert_eq!(9, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert!(restored.animal.base.on_ground);
        assert!((restored.animal.base.position.z - -3.25).abs() < 1.0e-9);
    }

    #[test]
    fn a_skeleton_in_the_sun_catches_fire_like_a_zombie() {
        let mut world = testing::flat_world(1);
        world.set_time(1000);
        world.skylight_subtracted = world.calculate_skylight_subtracted(1.0);

        let chunk = world.get_chunk_mut(0, 0).unwrap();
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                for y in 1..=4usize {
                    chunk.set_sky_light(x as u32, y as u32, z as u32, 15);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        let mut skeleton = Skeleton::spawn(Vec3::new(8.5, 1.0, 8.5));

        let mut lit = false;
        for _ in 0..200 {
            Zombie::burn_in_daylight(&mut skeleton.animal, &world, &mut rand);
            if skeleton.animal.fire > 0 {
                lit = true;
            }
        }

        assert!(lit);
    }
}
