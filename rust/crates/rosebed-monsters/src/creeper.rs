//! Port of `src/game/entity/Creeper.zig`.
//!
//! Ownership adaptations from Zig:
//! - `@fieldParentPtr` is gone. The attack callbacks are [`CreeperBehavior`],
//!   a struct borrowing `fuse`/`state`/`powered`, handed to
//!   [`Monster::update_action_state`]. The tests call the same logic through
//!   [`Creeper::attack`] / [`Creeper::attack_blocked`].
//! - `Animal.hurt` takes the death hook as an argument, so `dropFewItems` runs
//!   inline in [`Creeper::hurt`] instead of being installed at spawn.
//! - Allocators are gone: [`Creeper::deinit`] only clears the path.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::{Animal, Attacker, PlayerView, Players, Spec};
use crate::shims::assets;
use crate::shims::entity;
use crate::shims::mob::{self, Metadata, MetadataValue, MobEntity, Watched};
use crate::shims::monster::{self, Monster, MonsterBehavior};
use crate::shims::world::{self, Item, World};
use rosebed_entity_nbt::entity_nbt;

pub const MAX_HEALTH: i32 = monster::MAX_HEALTH;

#[derive(Clone, Debug)]
pub struct Creeper {
    pub animal: Animal,
    pub monster: Monster,
    pub fuse: i32,
    pub prev_fuse: i32,
    pub state: i8,
    pub powered: bool,
    pub pending_blast: Option<f32>,
    pub pending_drops: u8,
    pub pending_record: Option<Item>,
}

pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const IDLE_STATE: i8 = -1;
pub const LIT_STATE: i8 = 1;
pub const FUSE_TICKS: i32 = 30;
pub const FLASH_TICKS: f32 = 28.0;
pub const IGNITE_RANGE: f32 = 3.0;
pub const HOLD_RANGE: f32 = 7.0;
pub const BLAST_SIZE: f32 = 3.0;
pub const POWERED_BLAST_SIZE: f32 = 6.0;
pub const BLAST_IS_FLAMING: bool = false;
pub const FUSE_VOLUME: f32 = 1.0;
pub const FUSE_PITCH: f32 = 0.5;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    hurt_sound: Some(assets::sounds::mob::CREEPER),
    death_sound: Some(assets::sounds::mob::CREEPERDEATH),
    ..Spec::DEFAULT
};

impl Creeper {
    fn init(position: Vec3) -> Creeper {
        let mut creeper = Creeper {
            animal: Animal::spawn(position, SPEC),
            monster: Monster::default(),
            fuse: 0,
            prev_fuse: 0,
            state: IDLE_STATE,
            powered: false,
            pending_blast: None,
            pending_drops: 0,
            pending_record: None,
        };
        // Rust: `animal.on_death`, `animal.action_state` and the
        // `monster.attack` / `attack_blocked` slots are the documented
        // parent-pointer adaptation; see the module docs.
        creeper.animal.path_weight = Monster::block_path_weight;
        creeper
    }

    pub fn spawn(position: Vec3) -> Creeper {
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
        self.prev_fuse = self.fuse;
        self.monster.begin_tick();
        self.animal.tick_before_action(world_map, rand);

        if self.animal.health > 0 && self.animal.base.remote.is_none() {
            self.update_action_state(world_map, players, rand)?;
        }
        self.animal.tick_after_action(world_map, rand);

        if self.monster.target.is_none() && self.fuse > 0 {
            self.douse();
        }
        Ok(())
    }

    fn douse(&mut self) {
        douse(&mut self.fuse, &mut self.state);
    }

    /// The translated `monster.attack(...)` call the Zig tests make.
    pub fn attack(
        &mut self,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    ) {
        let Creeper {
            animal,
            monster,
            fuse,
            state,
            powered,
            pending_blast,
            ..
        } = self;
        let mut behavior = CreeperBehavior {
            fuse,
            state,
            powered: *powered,
            pending_blast,
        };
        behavior.attack(monster, animal, world_map, view, distance, rand);
    }

    /// The translated `monster.attack_blocked(...)` call.
    pub fn attack_blocked(
        &mut self,
        _world_map: &World,
        _view: PlayerView,
        _distance: f32,
        _rand: &mut JavaRandom,
    ) {
        if self.fuse > 0 {
            douse(&mut self.fuse, &mut self.state);
        }
    }

    pub fn update_action_state(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()> {
        let Creeper {
            animal,
            monster,
            fuse,
            state,
            powered,
            pending_blast,
            ..
        } = self;
        let mut behavior = CreeperBehavior {
            fuse,
            state,
            powered: *powered,
            pending_blast,
        };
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
        let Creeper {
            animal,
            monster,
            pending_drops,
            pending_record,
            ..
        } = self;
        let hurt = animal.hurt(world_map, amount, source, rand, |animal, rand| {
            // `dropFewItems`.
            *pending_drops = rand.next_int_bound(3) as u8;

            let Some(killer) = animal.killer else {
                return;
            };
            if killer.mob_type != Some(mob::SKELETON) {
                return;
            }
            *pending_record = if rand.next_int_bound(2) == 0 {
                Some(Item::record_13)
            } else {
                Some(Item::record_cat)
            };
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

    pub fn flash_time(&self, partial_ticks: f32) -> f32 {
        let prev = self.prev_fuse as f32;
        let now = self.fuse as f32;
        (prev + (now - prev) * partial_ticks) / FLASH_TICKS
    }

    pub fn swell_scale(&self, partial_ticks: f32) -> [f32; 3] {
        let flash = self.flash_time(partial_ticks);
        let wobble = 1.0 + util::sin(flash * 100.0) * flash * 0.01;

        let mut swell = flash.clamp(0.0, 1.0);
        swell *= swell;
        swell *= swell;

        let wide = (1.0 + swell * 0.4) * wobble;
        let tall = (1.0 + swell * 0.1) / wobble;
        [wide, tall, wide]
    }

    pub fn flash_whitening(&self, partial_ticks: f32) -> f32 {
        let flash = self.flash_time(partial_ticks);
        if ((flash * 10.0) as i32) % 2 == 0 {
            return 0.0;
        }
        (flash * 0.2).clamp(0.0, 1.0)
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops > 0 {
            let drops = Drops {
                count: self.pending_drops,
                record: None,
            };
            self.pending_drops = 0;
            return Some(drops);
        }

        let record = self.pending_record?;
        self.pending_record = None;
        Some(Drops {
            count: 1,
            record: Some(record),
        })
    }

    pub fn to_record(&self) -> entity_nbt::Creeper {
        entity_nbt::Creeper {
            living: self.animal.to_record(),
            powered: self.powered,
        }
    }

    pub fn from_record(record: entity_nbt::Creeper) -> Creeper {
        let mut creeper = Self::init(record.living.position);
        creeper.animal.restore(record.living);
        creeper.powered = record.powered;
        creeper
    }

    pub fn mob_watch(&self, out: &mut Watched) {
        out.add(WATCHED_STATE, MetadataValue::Byte(self.state));
        out.add(WATCHED_POWERED, MetadataValue::Byte(self.powered as i8));
    }

    pub fn mob_adopt(&mut self, metadata: &Metadata) {
        if let Some(state) = metadata.byte_at(WATCHED_STATE) {
            self.state = state;
        }
        if let Some(powered) = metadata.byte_at(WATCHED_POWERED) {
            self.powered = powered == 1;
        }
    }
}

fn douse(fuse: &mut i32, state: &mut i8) {
    *state = IDLE_STATE;
    *fuse -= 1;
    if *fuse < 0 {
        *fuse = 0;
    }
}

fn attack_entity(
    _monster: &mut Monster,
    animal: &mut Animal,
    fuse: &mut i32,
    state: &mut i8,
    powered: bool,
    pending_blast: &mut Option<f32>,
    world_map: &World,
    _view: PlayerView,
    distance: f32,
    _rand: &mut JavaRandom,
) {
    let reach = if *state > 0 { HOLD_RANGE } else { IGNITE_RANGE };
    if distance >= reach {
        douse(fuse, state);
        return;
    }

    if *fuse == 0 {
        world_map.play_sound_effect(
            animal.base.position,
            assets::sounds::random::FUSE,
            FUSE_VOLUME,
            FUSE_PITCH,
        );
    }

    *state = LIT_STATE;
    *fuse += 1;
    if *fuse >= FUSE_TICKS {
        *pending_blast = Some(if powered {
            POWERED_BLAST_SIZE
        } else {
            BLAST_SIZE
        });
        animal.dead = true;
    }
    _monster.has_attacked = true;
}

/// The fields Zig's `attackEntity` touches on `Creeper` itself, borrowed so
/// the shimmed `Monster` callback can reach them.
struct CreeperBehavior<'a> {
    fuse: &'a mut i32,
    state: &'a mut i8,
    powered: bool,
    pending_blast: &'a mut Option<f32>,
}

impl MonsterBehavior for CreeperBehavior<'_> {
    fn attack(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    ) {
        attack_entity(
            monster,
            animal,
            self.fuse,
            self.state,
            self.powered,
            self.pending_blast,
            world_map,
            view,
            distance,
            rand,
        );
    }

    fn attack_blocked(
        &mut self,
        _monster: &mut Monster,
        _animal: &mut Animal,
        _world_map: &World,
        _view: PlayerView,
        _distance: f32,
        _rand: &mut JavaRandom,
    ) {
        if *self.fuse > 0 {
            douse(self.fuse, self.state);
        }
    }
}

pub const WIRE_ID: u8 = 50;
pub const WATCHED_STATE: u8 = 16;
pub const WATCHED_POWERED: u8 = 17;

pub const MOB_TYPE: mob::Type =
    mob::Type::of::<Creeper>(entity_nbt::creeper_id, Some(WIRE_ID), true, true);

impl MobEntity for Creeper {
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
        Creeper::tick(self, world_map, players, rand)
    }

    fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        Creeper::hurt(self, world_map, amount, source, rand)
    }

    fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Creeper::can_spawn_here(self, world_map, rand)
    }

    fn take_drops(&mut self) -> Option<mob::Drops> {
        let drops = self.take_drops()?;
        Some(mob::Drops {
            count: drops.count,
            stack: drops.stack(),
        })
    }

    fn store(&self) -> world::nbt::Tag {
        entity_nbt::store_creeper(&self.to_record())
    }

    fn after_tick(&mut self, mut context: mob::Tick<'_>) -> Result<(), ()> {
        self.monster.deliver_attack(&mut self.animal, &mut context);

        let Some(size) = self.pending_blast else {
            return Ok(());
        };
        self.pending_blast = None;

        crate::shims::explosion::detonate(
            context.entities,
            context.world_map,
            context.roster,
            self.animal.base.position,
            size,
            BLAST_IS_FLAMING,
            context.rand,
        )
    }

    fn watch(&self, out: &mut Watched) {
        self.mob_watch(out);
    }

    fn adopt(&mut self, metadata: &Metadata) {
        self.mob_adopt(metadata);
    }

    fn spawn_at(position: Vec3, _rand: &mut JavaRandom) -> Creeper {
        Creeper::spawn(position)
    }

    fn load_from(compound: &world::nbt::Compound) -> Option<Creeper> {
        entity_nbt::load_creeper(compound).map(Creeper::from_record)
    }
}

/// One drop batch: either gunpowder (`count` of it) or a music record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreeperDrops {
    pub count: u8,
    pub record: Option<Item>,
}

pub type Drops = CreeperDrops;

impl CreeperDrops {
    pub fn stack(&self) -> world::Stack {
        if let Some(record) = self.record {
            return world::Stack {
                id: world::Id::Item(record),
                count: 1,
                meta: 0,
            };
        }
        world::Stack {
            id: world::Id::Item(Item::gunpowder),
            count: 1,
            meta: 0,
        }
    }
}

const _: () = ();

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::item::IdExt;
    use crate::shims::testing;

    #[test]
    fn a_creeper_lights_its_fuse_inside_three_blocks_and_holds_it_out_to_seven() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        creeper.attack(&world, player, 5.0, &mut rand);
        assert_eq!(0, creeper.fuse);
        assert_eq!(IDLE_STATE, creeper.state);
        assert!(!creeper.monster.has_attacked);

        creeper.attack(&world, player, 2.0, &mut rand);
        assert_eq!(1, creeper.fuse);
        assert_eq!(LIT_STATE, creeper.state);
        assert!(creeper.monster.has_attacked);

        creeper.attack(&world, player, 6.0, &mut rand);
        assert_eq!(2, creeper.fuse);

        creeper.attack(&world, player, 8.0, &mut rand);
        assert_eq!(1, creeper.fuse);
        assert_eq!(IDLE_STATE, creeper.state);
    }

    #[test]
    fn a_creeper_held_beside_the_player_for_thirty_ticks_blows_itself_up() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        for _ in 0..FUSE_TICKS - 1 {
            creeper.attack(&world, player, 1.0, &mut rand);
            assert!(creeper.pending_blast.is_none());
            assert!(!creeper.animal.dead);
        }

        creeper.attack(&world, player, 1.0, &mut rand);
        assert_eq!(Some(BLAST_SIZE), creeper.pending_blast);
        assert!(creeper.animal.dead);
    }

    #[test]
    fn a_charged_creeper_leaves_twice_the_crater() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));
        creeper.powered = true;
        creeper.fuse = FUSE_TICKS - 1;

        let player = PlayerView {
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        creeper.attack(&world, player, 1.0, &mut rand);

        assert_eq!(Some(POWERED_BLAST_SIZE), creeper.pending_blast);
    }

    #[test]
    fn a_creeper_that_loses_sight_of_the_player_lets_its_fuse_burn_back_down() {
        let world = testing::flat_world(1);
        let mut rand = JavaRandom::new(0);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));
        creeper.fuse = 10;
        creeper.state = LIT_STATE;

        let player = PlayerView {
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        creeper.attack_blocked(&world, player, 1.0, &mut rand);
        assert_eq!(9, creeper.fuse);
        assert_eq!(IDLE_STATE, creeper.state);

        creeper.fuse = 0;
        creeper.attack_blocked(&world, player, 1.0, &mut rand);
        assert_eq!(0, creeper.fuse);
    }

    #[test]
    fn a_creeper_with_nobody_to_chase_lets_its_fuse_burn_back_down() {
        let world = testing::flat_world(1);

        let mut rand = JavaRandom::new(5);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));
        creeper.fuse = 6;
        creeper.state = LIT_STATE;

        creeper.tick(&world, Players::default(), &mut rand).unwrap();

        assert_eq!(5, creeper.fuse);
        assert_eq!(IDLE_STATE, creeper.state);
        assert_eq!(6, creeper.prev_fuse);
    }

    #[test]
    fn a_fusing_creeper_stands_its_ground_instead_of_walking_on() {
        let world = testing::flat_world(1);

        let mut rand = JavaRandom::new(5);
        let mut creeper = Creeper::spawn(Vec3::new(8.5, 1.0, 8.5));
        creeper.animal.base.on_ground = true;

        let player = PlayerView {
            id: 1,
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        for _ in 0..5 {
            creeper
                .tick(&world, Players::one(&player), &mut rand)
                .unwrap();
        }

        assert!(creeper.monster.has_attacked);
        assert!(creeper.fuse > 0);
        assert!(creeper.animal.path.is_none());
        assert!((creeper.animal.base.position.x - 8.5).abs() < 0.5);
    }

    #[test]
    fn a_creeper_a_skeleton_killed_leaves_one_of_the_two_records_behind_its_gunpowder() {
        let world = World::new();
        let mut saw_13 = false;
        let mut saw_cat = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut creeper = Creeper::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = creeper.hurt(
                &world,
                MAX_HEALTH,
                Some(Attacker {
                    position: Vec3::new(6.0, 1.0, 8.0),
                    mob: 11,
                    mob_type: Some(mob::SKELETON),
                    ..Attacker::default()
                }),
                &mut rand,
            );

            let mut record: Option<Item> = None;
            while let Some(drops) = creeper.take_drops() {
                if let Some(dropped) = drops.record {
                    assert_eq!(1, drops.count);
                    assert_eq!(dropped, drops.stack().id.item());
                    record = Some(dropped);
                } else {
                    assert_eq!(Item::gunpowder, drops.stack().id.item());
                }
            }

            match record.expect("a skeleton kill must leave a record") {
                Item::record_13 => saw_13 = true,
                Item::record_cat => saw_cat = true,
                other => panic!("unexpected record {other:?}"),
            }
        }

        assert!(saw_13 && saw_cat);
    }

    #[test]
    fn only_a_skeletons_kill_leaves_a_record_and_a_stale_attacker_cannot_conjure_one() {
        let world = World::new();
        let mut rand = JavaRandom::new(0);

        let mut by_player = Creeper::spawn(Vec3::new(8.0, 1.0, 8.0));
        let _ = by_player.hurt(
            &world,
            MAX_HEALTH,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                player: 3,
                ..Attacker::default()
            }),
            &mut rand,
        );
        assert!(by_player.pending_record.is_none());

        let mut drowned = Creeper::spawn(Vec3::new(8.0, 1.0, 8.0));
        let _ = drowned.hurt(
            &world,
            1,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                mob: 11,
                mob_type: Some(mob::SKELETON),
                ..Attacker::default()
            }),
            &mut rand,
        );
        assert!(drowned.animal.is_alive());

        drowned.animal.hurt_resistance = 0;
        let _ = drowned
            .animal
            .hurt(&world, MAX_HEALTH, None, &mut rand, |_, _| {});
        assert!(!drowned.animal.is_alive());
        assert!(drowned.pending_record.is_none());
    }

    #[test]
    fn a_dying_creeper_drops_nought_to_two_gunpowder_but_one_that_detonates_leaves_nothing() {
        let world = testing::flat_world(1);
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut creeper = Creeper::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = creeper.hurt(&world, MAX_HEALTH, None, &mut rand);
            assert!(!creeper.animal.is_alive());

            if let Some(drops) = creeper.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(Item::gunpowder, drops.stack().id.item());
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }
        }

        assert!(dropped_nothing);
        assert!(dropped_something);

        let mut blast_rand = JavaRandom::new(0);
        let mut blown = Creeper::spawn(Vec3::new(8.0, 1.0, 8.0));
        blown.fuse = FUSE_TICKS - 1;
        let player = PlayerView {
            position: Vec3::new(8.5, 1.0, 8.0),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        blown.attack(&world, player, 1.0, &mut blast_rand);

        assert!(blown.animal.dead);
        assert!(blown.take_drops().is_none());
    }

    #[test]
    fn the_swell_grows_with_the_fuse_and_pinches_the_creeper_taller() {
        let mut creeper = Creeper::spawn(Vec3::ZERO);

        let calm = creeper.swell_scale(1.0);
        assert!((calm[0] - 1.0).abs() < 1.0e-6);
        assert!((calm[1] - 1.0).abs() < 1.0e-6);

        creeper.fuse = FUSE_TICKS;
        creeper.prev_fuse = FUSE_TICKS;
        let swollen = creeper.swell_scale(1.0);
        assert!(swollen[0] > calm[0]);
        assert!(swollen[2] > calm[2]);
        assert!(swollen[0] > swollen[1]);
    }

    #[test]
    fn the_flash_blinks_on_and_off_as_the_fuse_runs() {
        let mut creeper = Creeper::spawn(Vec3::ZERO);
        assert!((creeper.flash_whitening(1.0) - 0.0).abs() < 1.0e-6);

        let mut lit_frames: u32 = 0;
        let mut dark_frames: u32 = 0;
        let mut tick_count: i32 = 0;
        while tick_count <= FUSE_TICKS {
            creeper.prev_fuse = tick_count;
            creeper.fuse = tick_count;
            if creeper.flash_whitening(1.0) > 0.0 {
                lit_frames += 1;
            } else {
                dark_frames += 1;
            }
            tick_count += 1;
        }

        assert!(lit_frames > 0);
        assert!(dark_frames > 0);
    }

    #[test]
    fn a_creeper_keeps_its_charge_across_a_record_round_trip() {
        let mut creeper = Creeper::spawn(Vec3::new(12.5, 64.0, -3.25));
        creeper.powered = true;
        creeper.animal.health = 11;
        creeper.animal.yaw = 42.0;

        let restored = Creeper::from_record(creeper.to_record());

        assert!(restored.powered);
        assert_eq!(11, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);

        let mut plain = Creeper::spawn(Vec3::new(0.0, 64.0, 0.0));
        plain.animal.health = 20;
        assert!(!Creeper::from_record(plain.to_record()).powered);
    }

    #[test]
    fn a_creepers_fuse_and_charge_ride_along_as_watched_values() {
        let mut lit = Creeper::spawn(Vec3::ZERO);
        lit.state = LIT_STATE;
        lit.powered = true;

        let mut watched = Watched::default();
        (MOB_TYPE.watch)(&lit, &mut watched);

        let mut calm = Creeper::spawn(Vec3::ZERO);
        (MOB_TYPE.adopt)(&mut calm, &watched.view());

        assert_eq!(LIT_STATE, calm.state);
        assert!(calm.powered);
    }
}
