//! Port of `src/game/mob.zig`: the mob type registry.
//!
//! Rust adaptations:
//! - Zig's global `types`/`count` become a `Mutex<Registry>` (Rust has no
//!   mutable globals). `get` hands out a copy of the `Type`, which is `Copy`.
//! - `u5`/`u3` metadata keys and flag bits are widened to `u8`.
//! - `name` is a `&'static str` instead of Zig's `[]const u8`.
//! - `anyerror` becomes [`MobResult`].

use std::sync::{Mutex, PoisonError};

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shim::animal::{Animal, Attacker, Players};
use crate::shim::entity::Id as EntityId;
use crate::shim::net::{Metadata, MetadataValue, Watched};
use crate::shim::player::Player;
use crate::shim::world::{Stack, World};
use crate::shim::{Gpa, MobResult};

pub struct Drops {
    pub count: u8,
    pub stack: Stack,
}

pub struct Tick<'a> {
    pub entities: *mut (),
    pub gpa: Gpa,
    pub world_map: &'a mut World,
    pub roster: &'a [&'a Player],
    pub players: Players<'a>,
    pub rand: &'a mut JavaRandom,
}

impl Tick<'_> {
    pub fn player_by_id(&self, id: EntityId) -> Option<&Player> {
        self.roster
            .iter()
            .copied()
            .find(|player| player.base.id == id)
    }
}

pub type SpawnFn = fn(Gpa, Vec3, &mut JavaRandom) -> MobResult<*mut Animal>;
pub type TickFn =
    fn(*mut Animal, Gpa, &World, Players<'_>, &mut JavaRandom) -> MobResult<()>;
pub type TakeDropsFn = fn(*mut Animal) -> Option<Drops>;
pub type StoreFn = fn(*mut Animal, Gpa) -> MobResult<Tag>;
pub type LoadFn = fn(Gpa, Compound) -> MobResult<Option<*mut Animal>>;
pub type DestroyFn = fn(*mut Animal, Gpa);
pub type HurtFn = fn(*mut Animal, &World, i32, Option<Attacker>, &mut JavaRandom) -> bool;
pub type CanSpawnHereFn = fn(*const Animal, &World, i64, &mut JavaRandom) -> bool;
pub type AfterTickFn = fn(*mut Animal, Tick<'_>) -> MobResult<()>;
pub type OnDeathFn = fn(*mut Animal, Tick<'_>) -> MobResult<()>;
pub type WatchFn = fn(*const Animal, &mut Watched);
pub type AdoptFn = fn(*mut Animal, Metadata<'_>);

#[derive(Clone, Copy)]
pub struct Type {
    pub name: &'static str,
    pub wire_id: Option<u8>,
    pub monster: bool,
    pub vanishes_on_peaceful: bool,
    pub spawn: SpawnFn,
    pub tick: TickFn,
    pub take_drops: TakeDropsFn,
    pub store: StoreFn,
    pub load: LoadFn,
    pub destroy: DestroyFn,
    pub hurt: HurtFn,
    pub can_spawn_here: CanSpawnHereFn,
    pub after_tick: AfterTickFn,
    pub on_death: OnDeathFn,
    pub watch: WatchFn,
    pub adopt: AdoptFn,
}

fn ignore(_: *mut Animal, _: Tick<'_>) -> MobResult<()> {
    Ok(())
}

fn watch_nothing(_: *const Animal, _: &mut Watched) {}

fn adopt_nothing(_: *mut Animal, _: Metadata<'_>) {}

fn placeholder_spawn(_: Gpa, _: Vec3, _: &mut JavaRandom) -> MobResult<*mut Animal> {
    Err(crate::shim::MobError::new("no spawn function registered"))
}

fn placeholder_tick(
    _: *mut Animal,
    _: Gpa,
    _: &World,
    _: Players<'_>,
    _: &mut JavaRandom,
) -> MobResult<()> {
    Err(crate::shim::MobError::new("no tick function registered"))
}

fn placeholder_take_drops(_: *mut Animal) -> Option<Drops> {
    None
}

fn placeholder_store(_: *mut Animal, _: Gpa) -> MobResult<Tag> {
    Err(crate::shim::MobError::new("no store function registered"))
}

fn placeholder_load(_: Gpa, _: Compound) -> MobResult<Option<*mut Animal>> {
    Err(crate::shim::MobError::new("no load function registered"))
}

fn placeholder_destroy(_: *mut Animal, _: Gpa) {}

/// The field defaults of `mob.Type` (`hurtBase`, `canSpawnHereBase`,
/// `ignore`, `watchNothing`, `adoptNothing`), used with struct update syntax.
pub const DEFAULT_TYPE: Type = Type {
    name: "",
    wire_id: None,
    monster: false,
    vanishes_on_peaceful: false,
    spawn: placeholder_spawn,
    tick: placeholder_tick,
    take_drops: placeholder_take_drops,
    store: placeholder_store,
    load: placeholder_load,
    destroy: placeholder_destroy,
    hurt: hurt_base,
    can_spawn_here: can_spawn_here_base,
    after_tick: ignore,
    on_death: ignore,
    watch: watch_nothing,
    adopt: adopt_nothing,
};

pub const FLAGS_KEY: u8 = 0;
pub const BURNING_FLAG: u8 = 0;

pub fn watch(type_id: Id, animal: *const Animal, out: &mut Watched) {
    let mut flags: i8 = 0;
    if unsafe { (*animal).fire } > 0 {
        flags |= 1i8 << BURNING_FLAG;
    }
    out.add(FLAGS_KEY, MetadataValue::Byte(flags));
    (get(type_id).watch)(animal, out);
}

pub fn adopt(type_id: Id, animal: *mut Animal, metadata: Metadata<'_>) {
    if let Some(flags) = metadata.byte_at(FLAGS_KEY) {
        unsafe {
            (*animal).fire = if flags & (1i8 << BURNING_FLAG) != 0 { 1 } else { 0 };
        }
    }
    (get(type_id).adopt)(animal, metadata);
}

pub fn by_wire_id(id: u8) -> Option<Id> {
    let registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    for (type_id, entry) in registry.types[..registry.count].iter().enumerate() {
        let Some(wire) = entry.wire_id else { continue };
        if wire == id {
            return Some(type_id as Id);
        }
    }
    None
}

fn hurt_base(
    animal: *mut Animal,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    unsafe { (*animal).hurt(world_map, amount, source, rand) }
}

fn can_spawn_here_base(
    animal: *const Animal,
    world_map: &World,
    _: i64,
    _: &mut JavaRandom,
) -> bool {
    unsafe { (*animal).can_spawn_here(world_map) }
}

pub type Id = u16;
pub const CAPACITY: usize = 64;

const VANILLA: [Type; 14] = [
    crate::shim::mobs::pig::MOB_TYPE,
    crate::shim::mobs::sheep::MOB_TYPE,
    crate::shim::mobs::cow::MOB_TYPE,
    crate::shim::mobs::chicken::MOB_TYPE,
    crate::shim::mobs::slime::MOB_TYPE,
    crate::shim::mobs::wolf::MOB_TYPE,
    crate::shim::mobs::ghast::MOB_TYPE,
    crate::shim::mobs::creeper::MOB_TYPE,
    crate::shim::mobs::skeleton::MOB_TYPE,
    crate::shim::mobs::spider::MOB_TYPE,
    crate::shim::mobs::zombie::MOB_TYPE,
    crate::shim::mobs::pig_zombie::MOB_TYPE,
    crate::shim::mobs::squid::MOB_TYPE,
    crate::shim::mobs::giant::MOB_TYPE,
];

pub const PIG: Id = 0;
pub const SHEEP: Id = 1;
pub const COW: Id = 2;
pub const CHICKEN: Id = 3;
pub const SLIME: Id = 4;
pub const WOLF: Id = 5;
pub const GHAST: Id = 6;
pub const CREEPER: Id = 7;
pub const SKELETON: Id = 8;
pub const SPIDER: Id = 9;
pub const ZOMBIE: Id = 10;
pub const PIG_ZOMBIE: Id = 11;
pub const SQUID: Id = 12;
pub const GIANT: Id = 13;

struct Registry {
    types: [Type; CAPACITY],
    count: usize,
}

const fn initial_types() -> [Type; CAPACITY] {
    let mut out = [DEFAULT_TYPE; CAPACITY];
    let mut index = 0;
    while index < VANILLA.len() {
        out[index] = VANILLA[index];
        index += 1;
    }
    out
}

impl Registry {
    const fn new() -> Registry {
        Registry {
            types: initial_types(),
            count: VANILLA.len(),
        }
    }
}

static TYPES: Mutex<Registry> = Mutex::new(Registry::new());

pub fn get(id: Id) -> Type {
    let registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    assert!((id as usize) < registry.count);
    registry.types[id as usize]
}

pub fn registered() -> Id {
    let registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    registry.count as Id
}

pub fn register(entry: Type) -> Id {
    let mut registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(registry.count < CAPACITY);
    let index = registry.count;
    registry.types[index] = entry;
    registry.count += 1;
    index as Id
}

pub fn find(name: &str) -> Option<Id> {
    let registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    registry.types[..registry.count]
        .iter()
        .position(|entry| entry.name == name)
        .map(|id| id as Id)
}

pub fn reset() {
    let mut registry = TYPES.lock().unwrap_or_else(PoisonError::into_inner);
    registry.types = initial_types();
    registry.count = VANILLA.len();
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use super::*;
    use crate::shim::GPA;

    static REGISTRY_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn registry_test_lock() -> MutexGuard<'static, ()> {
        REGISTRY_TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rust stand-in for the `defer reset()` each registry test carries.
    struct ResetOnDrop;

    impl Drop for ResetOnDrop {
        fn drop(&mut self) {
            reset();
        }
    }

    #[test]
    fn the_vanilla_mob_types_keep_the_ids_the_save_format_is_written_against() {
        let _guard = registry_test_lock();

        assert_eq!(PIG, find("Pig").unwrap());
        assert_eq!(SHEEP, find("Sheep").unwrap());
        assert_eq!(COW, find("Cow").unwrap());
        assert_eq!(CHICKEN, find("Chicken").unwrap());
        assert_eq!(SLIME, find("Slime").unwrap());
        assert_eq!(WOLF, find("Wolf").unwrap());
        assert_eq!(GHAST, find("Ghast").unwrap());
        assert_eq!(CREEPER, find("Creeper").unwrap());
        assert_eq!(SKELETON, find("Skeleton").unwrap());
        assert_eq!(SPIDER, find("Spider").unwrap());
        assert_eq!(ZOMBIE, find("Zombie").unwrap());
        assert_eq!(PIG_ZOMBIE, find("PigZombie").unwrap());
        assert_eq!(SQUID, find("Squid").unwrap());
        assert_eq!(GIANT, find("Giant").unwrap());
        assert_eq!(14, registered());
    }

    #[test]
    fn the_vanilla_mob_types_carry_the_entity_ids_the_wire_spawns_them_by() {
        let _guard = registry_test_lock();

        assert_eq!(PIG, by_wire_id(90).unwrap());
        assert_eq!(SHEEP, by_wire_id(91).unwrap());
        assert_eq!(COW, by_wire_id(92).unwrap());
        assert_eq!(CHICKEN, by_wire_id(93).unwrap());
        assert_eq!(SLIME, by_wire_id(55).unwrap());
        assert_eq!(WOLF, by_wire_id(95).unwrap());
        assert_eq!(GHAST, by_wire_id(56).unwrap());
        assert_eq!(CREEPER, by_wire_id(50).unwrap());
        assert_eq!(SKELETON, by_wire_id(51).unwrap());
        assert_eq!(SPIDER, by_wire_id(52).unwrap());
        assert_eq!(ZOMBIE, by_wire_id(54).unwrap());
        assert_eq!(PIG_ZOMBIE, by_wire_id(57).unwrap());
        assert_eq!(SQUID, by_wire_id(94).unwrap());
        assert_eq!(GIANT, by_wire_id(53).unwrap());
    }

    #[test]
    fn a_type_with_no_entity_id_of_its_own_is_never_spawned_over_the_wire() {
        let _guard = registry_test_lock();
        let _reset = ResetOnDrop;
        let pig = get(PIG);

        let custom = register(Type {
            name: "Rosebug",
            spawn: pig.spawn,
            tick: pig.tick,
            take_drops: pig.take_drops,
            store: pig.store,
            load: pig.load,
            destroy: pig.destroy,
            ..DEFAULT_TYPE
        });

        assert_eq!(None, get(custom).wire_id);
    }

    #[test]
    fn every_mob_watches_the_burning_flag_vanilla_puts_in_slot_zero() {
        let _guard = registry_test_lock();
        let gpa = GPA;
        let mut rand = JavaRandom::new(7);

        let animal = (get(COW).spawn)(gpa, Vec3::new(0.0, 0.0, 0.0), &mut rand).unwrap();

        let mut watched = Watched::default();
        watch(COW, animal, &mut watched);
        assert_eq!(0, watched.view().byte_at(FLAGS_KEY).unwrap());

        unsafe {
            (*animal).fire = 12;
        }
        watched = Watched::default();
        watch(COW, animal, &mut watched);
        assert_eq!(1, watched.view().byte_at(FLAGS_KEY).unwrap());

        unsafe {
            (*animal).fire = 0;
        }
        adopt(COW, animal, watched.view());
        assert!(unsafe { (*animal).fire } > 0);

        (get(COW).destroy)(animal, gpa);
    }

    #[test]
    fn a_registered_type_lands_after_the_vanilla_ones_and_answers_to_its_name() {
        let _guard = registry_test_lock();
        let _reset = ResetOnDrop;
        let pig = get(PIG);

        let custom = register(Type {
            name: "Rosebug",
            spawn: pig.spawn,
            tick: pig.tick,
            take_drops: pig.take_drops,
            store: pig.store,
            load: pig.load,
            destroy: pig.destroy,
            ..DEFAULT_TYPE
        });

        assert_eq!(14, custom);
        assert_eq!(custom, find("Rosebug").unwrap());
        assert_eq!("Rosebug", get(custom).name);
        assert_eq!(15, registered());
    }
}
