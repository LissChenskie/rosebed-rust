//! Port of `src/game/entity/Pig.zig`.

use rosebed_animal::animal::{self, Animal, Players, Spec};
use rosebed_core::math::Vec3;

use crate::shims::Error;
use crate::shims::assets;
use crate::shims::mob::{self, Metadata, MetadataValue, Watched};
use crate::shims::world::{self, JavaRandom, World};

pub const WIDTH: f64 = 0.9;
pub const HEIGHT: f64 = 0.9;
pub const MAX_HEALTH: i32 = 10;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    step_height: animal::DEFAULT_STEP_HEIGHT,
    movement: animal::Movement::Walking,
    immune_to_fire: false,
    breathes_underwater: false,
    takes_fall_damage: true,
    move_speed: animal::DEFAULT_MOVE_SPEED,
    eye_fraction: animal::EYE_HEIGHT_FRACTION,
    living_sound: Some(assets::sounds::mob::PIG),
    living_sound_of: None,
    hurt_sound: Some(assets::sounds::mob::PIG),
    death_sound: Some(assets::sounds::mob::PIG_DEATH),
    sound_volume: animal::DEFAULT_SOUND_VOLUME,
    talk_interval: animal::PASSIVE_TALK_INTERVAL,
};

/// `Pig` embeds its `Animal` as the first field, like every animal.
#[repr(C)]
pub struct Pig {
    pub animal: Animal,
    pub saddled: bool,
    pub pending_drops: u8,
    pub drops_cooked: bool,
}

impl Pig {
    pub fn spawn(position: Vec3) -> Pig {
        let mut pig = Pig {
            animal: animal::spawn(position, SPEC),
            saddled: false,
            pending_drops: 0,
            drops_cooked: false,
        };
        pig.animal.on_death = Self::drop_few_items;
        pig
    }

    pub fn deinit(&mut self) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        world_map: &World,
        players: Players,
        rand: &mut JavaRandom,
    ) -> Result<(), Error> {
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
        // Mirrors `@fieldParentPtr("animal", animal)`.
        let self_ptr = animal as *mut Animal as *mut Pig;
        let drops = rand.next_int_bound(3) as u8;
        let cooked = animal.fire > 0;
        // SAFETY: `animal` is the first field of a live `Pig`.
        unsafe {
            (*self_ptr).pending_drops = drops;
            (*self_ptr).drops_cooked = cooked;
        }
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops == 0 {
            return None;
        }
        let drops = Drops {
            count: self.pending_drops,
            id: if self.drops_cooked {
                world::Item::pork_cooked
            } else {
                world::Item::pork_raw
            },
        };
        self.pending_drops = 0;
        Some(drops)
    }

    pub fn to_record(&self) -> world::entity_nbt::Pig {
        world::entity_nbt::Pig {
            living: self.animal.to_record(),
            saddled: self.saddled,
        }
    }

    pub fn from_record(record: world::entity_nbt::Pig) -> Pig {
        let mut pig = Pig::spawn(record.living.position);
        pig.animal.restore(record.living);
        pig.saddled = record.saddled;
        pig
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub id: world::Item,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(self.id),
            count: 1,
            meta: 0,
        }
    }
}

pub const WIRE_ID: u8 = 90;
/// The metadata key of the saddle flag (a `u5` in the original).
pub const WATCHED_SADDLE: u8 = 16;

pub const MOB_TYPE: mob::Type = mob::Type {
    name: "Pig",
    wire_id: Some(WIRE_ID),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    watch: mob_watch,
    adopt: mob_adopt,
};

fn mob_watch(animal: &Animal, out: &mut Watched) {
    // Mirrors `@fieldParentPtr("animal", animal)`.
    let self_ptr = animal as *const Animal as *const Pig;
    // SAFETY: `animal` is the first field of a live `Pig`.
    let pig = unsafe { &*self_ptr };
    out.add(
        WATCHED_SADDLE,
        MetadataValue::Byte(if pig.saddled { 1 } else { 0 }),
    );
}

fn mob_adopt(animal: &mut Animal, metadata: Metadata) {
    // Mirrors `@fieldParentPtr("animal", animal)`.
    let self_ptr = animal as *mut Animal as *mut Pig;
    // SAFETY: `animal` is the first field of a live `Pig`.
    let pig = unsafe { &mut *self_ptr };
    let Some(flags) = metadata.byte_at(WATCHED_SADDLE) else {
        return;
    };
    pig.saddled = flags & 1 != 0;
}

fn mob_spawn(position: Vec3, _rand: &mut JavaRandom) -> Result<*mut Animal, Error> {
    let mut pig = Box::new(Pig::spawn(position));
    let animal: *mut Animal = &mut pig.animal;
    std::mem::forget(pig);
    Ok(animal)
}

fn mob_tick(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) -> Result<(), Error> {
    let self_ptr = animal as *mut Animal as *mut Pig;
    // SAFETY: `animal` is the first field of a live `Pig`.
    unsafe { (*self_ptr).tick(world_map, players, rand) }
}

fn mob_take_drops(animal: &mut Animal) -> Option<mob::Drops> {
    let self_ptr = animal as *mut Animal as *mut Pig;
    // SAFETY: `animal` is the first field of a live `Pig`.
    let drops = unsafe { (*self_ptr).take_drops() }?;
    Some(mob::Drops {
        count: drops.count,
        stack: drops.stack(),
    })
}

fn mob_store(animal: &mut Animal) -> Result<world::nbt::Tag, Error> {
    let self_ptr = animal as *mut Animal as *mut Pig;
    // SAFETY: `animal` is the first field of a live `Pig`.
    let record = unsafe { (*self_ptr).to_record() };
    Ok(world::entity_nbt::store_pig(&record))
}

fn mob_load(entity: world::nbt::Compound) -> Result<Option<*mut Animal>, Error> {
    let Some(record) = world::entity_nbt::load_pig(&entity) else {
        return Ok(None);
    };
    let mut pig = Box::new(Pig::from_record(record));
    let animal: *mut Animal = &mut pig.animal;
    std::mem::forget(pig);
    Ok(Some(animal))
}

fn mob_destroy(animal: *mut Animal) {
    // SAFETY: `animal` came from `mob_spawn`/`mob_load`, which leaked a
    // `Box<Pig>` whose first field is the animal.
    unsafe {
        drop(Box::from_raw(animal as *mut Pig));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dying_pig_drops_nought_to_two_porkchops() {
        let w = World::init();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed as i64);
            let mut pig = Pig::spawn(Vec3::new(8.0, 1.0, 8.0));

            pig.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
            assert!(!pig.animal.is_alive());

            if let Some(drops) = pig.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(world::Item::pork_raw, drops.id);
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(pig.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
    }

    #[test]
    fn a_pig_that_burned_to_death_drops_its_porkchops_cooked() {
        let w = World::init();
        let mut rand = JavaRandom::new(0);
        let mut pig = Pig::spawn(Vec3::new(8.0, 1.0, 8.0));
        pig.animal.fire = 5;

        pig.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
        pig.pending_drops = 1;

        assert_eq!(world::Item::pork_cooked, pig.take_drops().unwrap().id);
    }

    #[test]
    #[ignore = "needs Animal movement/fall physics and World collision, which are not ported yet"]
    fn a_pig_that_died_of_something_other_than_a_hit_still_drops() {
        let w = crate::shims::world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut pig = Pig::spawn(Vec3::new(8.5, 90.0, 8.5));

        for _ in 0..200 {
            pig.animal.tick(&w, Players::default(), &mut rand);
            if !pig.animal.is_alive() {
                break;
            }
        }

        assert!(!pig.animal.is_alive());
        assert!(pig.pending_drops <= 2);
    }

    #[test]
    fn a_pig_keeps_its_saddle_and_its_wounds_across_a_record_round_trip() {
        let mut pig = Pig::spawn(Vec3::new(12.5, 64.0, -3.25));
        pig.animal.health = 6;
        pig.animal.yaw = 42.0;
        pig.animal.fire = 40;
        pig.animal.base.on_ground = true;
        pig.saddled = true;

        let restored = Pig::from_record(pig.to_record());

        assert_eq!(6, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert_eq!(40, restored.animal.fire);
        assert!(restored.animal.base.on_ground);
        assert!(restored.saddled);
        assert!((restored.animal.base.position.x - 12.5).abs() < 1.0e-9);
    }

    #[test]
    fn a_pigs_saddle_survives_being_watched_and_adopted_back() {
        let mut saddled = Pig::spawn(Vec3::new(0.0, 0.0, 0.0));
        saddled.saddled = true;

        let mut watched = Watched::default();
        mob::watch(mob::PIG, &saddled.animal, &mut watched);

        let mut bare = Pig::spawn(Vec3::new(0.0, 0.0, 0.0));
        mob::adopt(mob::PIG, &mut bare.animal, watched.view());

        assert!(bare.saddled);
    }
}
