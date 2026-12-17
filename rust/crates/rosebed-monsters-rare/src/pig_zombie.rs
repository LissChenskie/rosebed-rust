//! Port of `src/game/entity/PigZombie.zig`.

use rosebed_core::math::Vec3;

use crate::shim::animal::{self, Animal, Attacker, Players};
use crate::shim::assets;
use crate::shim::entities::Entities;
use crate::shim::gpa::Gpa;
use crate::shim::mob::{self, Tick};
use crate::shim::monster::{self, Monster};
use crate::shim::world::{self, Difficulty, JavaRandom, World};
use crate::shim::zombie;
use crate::shim::AnyResult;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut PigZombie {
    unsafe { &mut *animal.cast::<PigZombie>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a PigZombie {
    unsafe { &*animal.cast::<PigZombie>() }
}

#[repr(C)]
pub struct PigZombie {
    pub animal: Animal,
    pub monster: Monster,
    pub ticks_existed: i32,
    pub anger_level: i32,
    pub angry_sound_delay: i32,
    pub rouses_horde: Option<animal::EntityId>,
    pub pending_drops: u8,
}

pub const max_health: i32 = monster::max_health;
pub const width: f64 = zombie::width;
pub const height: f64 = zombie::height;
pub const idle_move_speed: f32 = zombie::move_speed;

pub const chase_move_speed: f32 = 0.95;
pub const attack_strength: i32 = 5;
pub const anger_base: i32 = 400;
pub const anger_spread: i32 = 400;
pub const horde_reach: f64 = 32.0;
pub const angry_sound_spread: i32 = 40;
pub const angry_volume_scale: f32 = 2.0;
pub const angry_pitch_scale: f32 = 1.8;

pub fn spec() -> animal::Spec {
    animal::Spec {
        width,
        height,
        max_health,
        move_speed: idle_move_speed,
        immune_to_fire: true,
        living_sound: Some(assets::sounds::mob::zombiepig::zpig),
        hurt_sound: Some(assets::sounds::mob::zombiepig::zpighurt),
        death_sound: Some(assets::sounds::mob::zombiepig::zpigdeath),
        ..animal::Spec::default()
    }
}

fn init(position: Vec3) -> PigZombie {
    let mut self_ = PigZombie {
        animal: animal::spawn(position, spec()),
        monster: monster::with_attack_strength(attack_strength),
        ticks_existed: 0,
        anger_level: 0,
        angry_sound_delay: 0,
        rouses_horde: None,
        pending_drops: 0,
    };
    self_.animal.on_death = drop_few_items;
    self_.animal.action_state = update_action_state;
    self_.animal.path_weight = Monster::block_path_weight;
    self_
}

pub fn spawn(position: Vec3) -> PigZombie {
    init(position)
}

impl PigZombie {
    pub fn spawn(position: Vec3) -> PigZombie {
        init(position)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.ticks_existed += 1;
        self.monster.begin_tick(&mut self.animal);
        self.animal.move_speed = if self.monster.target.is_some() {
            chase_move_speed
        } else {
            idle_move_speed
        };
        if self.angry_sound_delay > 0 {
            self.angry_sound_delay -= 1;
            if self.angry_sound_delay == 0 {
                self.play_angry_sound(world_map, rand);
            }
        }
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    pub fn become_angry_at(&mut self, player: animal::EntityId, rand: &mut JavaRandom) {
        self.monster.target = Some(player);
        self.anger_level = anger_base + rand.next_int_bound(anger_spread);
        self.angry_sound_delay = rand.next_int_bound(angry_sound_spread);
    }

    fn play_angry_sound(&self, world_map: &World, rand: &mut JavaRandom) {
        world_map.play_sound_effect(
            self.animal.base.position,
            assets::sounds::mob::zombiepig::zpigangry,
            self.animal.sound_volume * angry_volume_scale,
            ((rand.next_float() - rand.next_float()) * 0.2 + 1.0) * angry_pitch_scale,
        );
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        if let Some(from) = source {
            if from.player != animal::no_id {
                self.rouses_horde = Some(from.player);
                self.become_angry_at(from.player, rand);
            }
        }

        if !self.animal.hurt(world_map, amount, source, rand) {
            return false;
        }

        if let Some(from) = source {
            if from.player != animal::no_id {
                self.monster.target = Some(from.player);
            }
        }
        true
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        if !world_map.difficulty.at_least(Difficulty::Easy) {
            return false;
        }

        let bbox = self.animal.base.bounding_box();
        !crate::shim::physics::is_box_obstructed(world_map, bbox)
            && !crate::shim::physics::is_any_liquid(world_map, bbox)
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn to_record(&self) -> world::entity_nbt::PigZombie {
        world::entity_nbt::PigZombie {
            living: self.animal.to_record(),
            anger: self.anger_level as i16,
        }
    }

    pub fn from_record(record: world::entity_nbt::PigZombie) -> PigZombie {
        let mut self_ = init(record.living.position);
        self_.animal.restore(record.living);
        self_.anger_level = record.anger as i32;
        self_
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops == 0 {
            return None;
        }
        let drops = Drops { count: self.pending_drops };
        self.pending_drops = 0;
        Some(drops)
    }
}

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<PigZombie>()) };
    zombie::burn_in_daylight(animal, world_map, rand);
    self_.monster.update_action_state(
        animal,
        world_map,
        players,
        rand,
        self_.anger_level != 0,
    )
}

fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<PigZombie>()) };
    self_.pending_drops = rand.next_int_bound(3) as u8;
}

#[derive(Clone, Copy)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(world::Item::pork_cooked),
            count: 1,
            meta: 0,
        }
    }
}

pub const wire_id: u8 = 57;

pub static mob_type: mob::Type = mob::Type {
    name: "PigZombie",
    wire_id: Some(wire_id),
    monster: true,
    vanishes_on_peaceful: true,
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    can_spawn_here: mob_can_spawn_here,
    hurt: mob_hurt,
    after_tick: mob_after_tick,
    ..mob::DEFAULT_TYPE
};

fn mob_spawn(gpa: Gpa, position: Vec3, _rand: &mut JavaRandom) -> AnyResult<*mut Animal> {
    let self_ = gpa.create(spawn(position));
    Ok(unsafe { &mut (*self_).animal })
}

fn mob_tick(
    animal: *mut Animal,
    gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    parent(animal).tick(gpa, world_map, players, rand)
}

fn mob_take_drops(animal: *mut Animal) -> Option<mob::Drops> {
    let self_ = parent(animal);
    let drops = self_.take_drops()?;
    Some(mob::Drops { count: drops.count, stack: drops.stack() })
}

fn mob_hurt(
    animal: *mut Animal,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    parent(animal).hurt(world_map, amount, source, rand)
}

fn mob_store(animal: *mut Animal, gpa: Gpa) -> AnyResult<world::nbt::Tag> {
    Ok(world::entity_nbt::store_pig_zombie(&parent_const(animal).to_record()))
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_pig_zombie(entity) else { return Ok(None) };
    let self_ = gpa.create(PigZombie::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_can_spawn_here(
    animal: *const Animal,
    world_map: &World,
    _world_seed: i64,
    _rand: &mut JavaRandom,
) -> bool {
    parent_const(animal).can_spawn_here(world_map)
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<PigZombie>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

fn mob_after_tick(animal: *mut Animal, context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);

    if let Some(attacker) = self_.rouses_horde {
        self_.rouses_horde = None;
        let entities = unsafe { &mut *context.entities };
        self_.rouse_horde(entities, attacker, context.rand);
    }

    monster::deliver_attack(&mut self_.monster, &mut self_.animal, context);
    Ok(())
}

impl PigZombie {
    fn rouse_horde(&mut self, entities: &mut Entities, attacker: animal::EntityId, rand: &mut JavaRandom) {
        let bbox = self
            .animal
            .base
            .bounding_box()
            .expand(horde_reach, horde_reach, horde_reach);
        let mut horde = entities.of::<PigZombie>(mob::pig_zombie);
        while let Some(other) = horde.next() {
            if other as *const PigZombie == self as *const PigZombie {
                continue;
            }
            let other = unsafe { &mut *other };
            if !bbox.intersects(other.animal.base.bounding_box()) {
                continue;
            }
            other.become_angry_at(attacker, rand);
        }
    }
}

impl crate::shim::entities::MobView for PigZombie {
    const TYPE_ID: mob::Id = mob::pig_zombie;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::animal::PlayerView;
    use crate::shim::world::{Block, BlockPos, IdExt};

    #[test]
    fn a_calm_pig_zombie_ignores_the_player_an_angered_one_hunts_them_down() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut self_ = PigZombie::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            id: 3,
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let players = Players::one(&player);

        assert!(
            self_
                .monster
                .find_player_to_attack(&self_.animal, &w, players, self_.anger_level != 0)
                .is_none()
        );

        self_.become_angry_at(player.id, &mut rand);
        assert_eq!(
            Some(3),
            self_
                .monster
                .find_player_to_attack(&self_.animal, &w, players, self_.anger_level != 0)
        );
        assert!(self_.anger_level >= anger_base);
        assert!(self_.anger_level < anger_base + anger_spread);
    }

    #[test]
    fn an_angered_pig_zombie_walks_the_player_down_and_speeds_up_to_do_it() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(None);

        let mut rand = JavaRandom::new(7);
        let mut self_ = PigZombie::spawn(Vec3::new(8.5, 1.0, 8.5));
        self_.animal.base.on_ground = true;

        let player = PlayerView {
            id: 1,
            position: Vec3::new(20.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        self_.become_angry_at(player.id, &mut rand);

        let started = self_.animal.distance_squared_to(player.position);
        for _ in 0..200 {
            self_
                .tick(gpa, &w, Players::one(&player), &mut rand)
                .unwrap();
        }

        assert_eq!(chase_move_speed, self_.animal.move_speed);
        assert!(self_.animal.distance_squared_to(player.position) < started);
    }

    #[test]
    fn a_calm_pig_zombie_keeps_to_the_slower_of_its_two_paces() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(None);

        let mut rand = JavaRandom::new(7);
        let mut self_ = PigZombie::spawn(Vec3::new(8.5, 1.0, 8.5));
        self_.animal.base.on_ground = true;

        let player = PlayerView {
            id: 1,
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        for _ in 0..200 {
            self_
                .tick(gpa, &w, Players::one(&player), &mut rand)
                .unwrap();
            assert_eq!(idle_move_speed, self_.animal.move_speed);
        }

        assert!(self_.monster.target.is_none());
    }

    #[test]
    fn a_hit_from_a_player_angers_the_pig_zombie_at_whoever_struck_it() {
        let mut w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut self_ = PigZombie::spawn(Vec3::new(8.0, 1.0, 8.0));

        assert!(self_.hurt(
            &w,
            3,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                player: 11,
                ..Attacker::default()
            }),
            &mut rand
        ));

        assert!(self_.anger_level > 0);
        assert_eq!(Some(11), self_.monster.target);
        assert_eq!(Some(11), self_.rouses_horde);
        w.deinit();
    }

    #[test]
    fn damage_from_no_player_leaves_the_pig_zombie_calm() {
        let mut w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut self_ = PigZombie::spawn(Vec3::new(8.0, 1.0, 8.0));

        assert!(self_.hurt(&w, 1, None, &mut rand));
        assert!(self_.hurt(
            &w,
            4,
            Some(Attacker { position: Vec3::new(6.0, 1.0, 8.0), ..Attacker::default() }),
            &mut rand
        ));

        assert_eq!(0, self_.anger_level);
        assert!(self_.monster.target.is_none());
        w.deinit();
    }

    #[test]
    fn a_dying_pig_zombie_drops_nought_to_two_cooked_porkchops() {
        let mut w = World::new();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut self_ = PigZombie::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = self_.animal.hurt(&w, max_health, None, &mut rand);
            assert!(!self_.animal.is_alive());

            if let Some(drops) = self_.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(world::Item::pork_cooked, drops.stack().id.item());
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(self_.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
        w.deinit();
    }

    #[test]
    fn a_pig_zombie_keeps_its_grudge_across_a_record_round_trip() {
        let mut self_ = PigZombie::spawn(Vec3::new(12.5, 64.0, -3.25));
        self_.anger_level = 617;
        self_.animal.health = 14;
        self_.animal.yaw = 42.0;
        self_.animal.base.on_ground = true;

        let restored = PigZombie::from_record(self_.to_record());

        assert_eq!(617, restored.anger_level);
        assert_eq!(14, restored.animal.health);
        assert!((42.0f32 - restored.animal.yaw).abs() < 1.0e-6);
        assert!(restored.animal.base.on_ground);
        assert!((-3.25f64 - restored.animal.base.position.z).abs() < 1.0e-9);
    }

    #[test]
    fn a_pig_zombie_spawns_wherever_it_fits_and_stays_dry_however_bright_the_nether_is() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(1);

        let clear = PigZombie::spawn(Vec3::new(8.5, 1.0, 8.5));
        assert!(clear.can_spawn_here(&w));

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..rosebed_chunk::chunk::WIDTH as u32 {
                for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                    chunk.set_block_light(x, 1, z, 15);
                }
            }
        }
        assert!(clear.can_spawn_here(&w));

        w.set_block(BlockPos::new(8, 2, 8), Block::stone);
        assert!(!clear.can_spawn_here(&w));

        w.set_block(BlockPos::new(8, 2, 8), Block::stationary_water);
        assert!(!clear.can_spawn_here(&w));
    }
}
