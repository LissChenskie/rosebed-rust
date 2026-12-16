//! Port of `src/game/entity/Cow.zig`.

use rosebed_animal::animal::{self, Animal, Players, Spec};
use rosebed_core::math::Vec3;

use crate::shims::Error;
use crate::shims::assets;
use crate::shims::mob;
use crate::shims::world::{self, JavaRandom, World};

pub const WIDTH: f64 = 0.9;
pub const HEIGHT: f64 = 1.3;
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
    living_sound: Some(assets::sounds::mob::COW),
    living_sound_of: None,
    hurt_sound: Some(assets::sounds::mob::COW_HURT),
    death_sound: Some(assets::sounds::mob::COW_HURT),
    sound_volume: 0.4,
    talk_interval: animal::PASSIVE_TALK_INTERVAL,
};

/// Using a bucket on a cow fills it with milk.
pub fn interact(held: Option<world::Item>) -> Option<world::Item> {
    let item = held?;
    if item == world::Item::bucket {
        Some(world::Item::bucket_milk)
    } else {
        None
    }
}

/// `Cow` embeds its `Animal` as the first field, like every animal.
#[repr(C)]
pub struct Cow {
    pub animal: Animal,
    pub pending_drops: u8,
}

impl Cow {
    pub fn spawn(position: Vec3) -> Cow {
        let mut cow = Cow {
            animal: animal::spawn(position, SPEC),
            pending_drops: 0,
        };
        cow.animal.on_death = Self::drop_few_items;
        cow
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
        let self_ptr = animal as *mut Animal as *mut Cow;
        let drops = rand.next_int_bound(3) as u8;
        // SAFETY: `animal` is the first field of a live `Cow`.
        unsafe {
            (*self_ptr).pending_drops = drops;
        }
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

    pub fn to_record(&self) -> world::entity_nbt::Cow {
        world::entity_nbt::Cow {
            living: self.animal.to_record(),
        }
    }

    pub fn from_record(record: world::entity_nbt::Cow) -> Cow {
        let mut cow = Cow::spawn(record.living.position);
        cow.animal.restore(record.living);
        cow
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(world::Item::leather),
            count: 1,
            meta: 0,
        }
    }
}

pub const WIRE_ID: u8 = 92;

pub const MOB_TYPE: mob::Type = mob::Type {
    name: "Cow",
    wire_id: Some(WIRE_ID),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    watch: mob::watch_nothing,
    adopt: mob::adopt_nothing,
};

fn mob_spawn(position: Vec3, _rand: &mut JavaRandom) -> Result<*mut Animal, Error> {
    let mut cow = Box::new(Cow::spawn(position));
    let animal: *mut Animal = &mut cow.animal;
    std::mem::forget(cow);
    Ok(animal)
}

fn mob_tick(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) -> Result<(), Error> {
    let self_ptr = animal as *mut Animal as *mut Cow;
    // SAFETY: `animal` is the first field of a live `Cow`.
    unsafe { (*self_ptr).tick(world_map, players, rand) }
}

fn mob_take_drops(animal: &mut Animal) -> Option<mob::Drops> {
    let self_ptr = animal as *mut Animal as *mut Cow;
    // SAFETY: `animal` is the first field of a live `Cow`.
    let drops = unsafe { (*self_ptr).take_drops() }?;
    Some(mob::Drops {
        count: drops.count,
        stack: drops.stack(),
    })
}

fn mob_store(animal: &mut Animal) -> Result<world::nbt::Tag, Error> {
    let self_ptr = animal as *mut Animal as *mut Cow;
    // SAFETY: `animal` is the first field of a live `Cow`.
    let record = unsafe { (*self_ptr).to_record() };
    Ok(world::entity_nbt::store_cow(&record))
}

fn mob_load(entity: world::nbt::Compound) -> Result<Option<*mut Animal>, Error> {
    let Some(record) = world::entity_nbt::load_cow(&entity) else {
        return Ok(None);
    };
    let mut cow = Box::new(Cow::from_record(record));
    let animal: *mut Animal = &mut cow.animal;
    std::mem::forget(cow);
    Ok(Some(animal))
}

fn mob_destroy(animal: *mut Animal) {
    // SAFETY: `animal` came from `mob_spawn`/`mob_load`, which leaked a
    // `Box<Cow>` whose first field is the animal.
    unsafe {
        drop(Box::from_raw(animal as *mut Cow));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dying_cow_drops_nought_to_two_hides() {
        let w = World::init();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed as i64);
            let mut cow = Cow::spawn(Vec3::new(8.0, 1.0, 8.0));

            cow.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
            assert!(!cow.animal.is_alive());

            if let Some(drops) = cow.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(world::Id::Item(world::Item::leather), drops.stack().id);
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(cow.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
    }

    #[test]
    fn a_cow_that_burned_to_death_still_leaves_plain_leather() {
        let w = World::init();
        let mut rand = JavaRandom::new(0);
        let mut cow = Cow::spawn(Vec3::new(8.0, 1.0, 8.0));
        cow.animal.fire = 5;

        cow.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
        cow.pending_drops = 1;

        assert_eq!(
            world::Id::Item(world::Item::leather),
            cow.take_drops().unwrap().stack().id
        );
    }

    #[test]
    fn a_cow_keeps_its_wounds_across_a_record_round_trip() {
        let mut cow = Cow::spawn(Vec3::new(12.5, 64.0, -3.25));
        cow.animal.health = 3;
        cow.animal.yaw = 42.0;
        cow.animal.base.on_ground = true;

        let restored = Cow::from_record(cow.to_record());

        assert_eq!(3, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert!(restored.animal.base.on_ground);
        assert!((restored.animal.base.position.x - 12.5).abs() < 1.0e-9);
    }
}
