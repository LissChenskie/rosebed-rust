//! PORT-STUB: minimal local stand-in for `src/game/mob.zig`.
//!
//! The registry surface these six monsters implement (`Type`, `Drops`,
//! `Tick`, `Watched`, `Metadata`) is mirrored. The vanilla table is reduced to
//! the ids of the six ported mobs; `watch`/`adopt` dispatch to the two that
//! override them (Slime and Wolf), and `get` returns a default type because no
//! other mob is registered here.

use rosebed_core::math::Vec3;

use crate::shim::animal::{Animal, Attacker, EntityId, Players};
use crate::shim::entities::Entities;
use crate::shim::gpa::Gpa;
use crate::shim::player::Player;
use crate::shim::world::{self, JavaRandom, World};
use crate::shim::{AnyResult, AnyError};

pub type Id = u16;

pub const pig: Id = 0;
pub const sheep: Id = 1;
pub const cow: Id = 2;
pub const chicken: Id = 3;
pub const slime: Id = 4;
pub const wolf: Id = 5;
pub const ghast: Id = 6;
pub const creeper: Id = 7;
pub const skeleton: Id = 8;
pub const spider: Id = 9;
pub const zombie: Id = 10;
pub const pig_zombie: Id = 11;
pub const squid: Id = 12;
pub const giant: Id = 13;

#[derive(Clone, Copy, Debug)]
pub struct Drops {
    pub count: u8,
    pub stack: world::Stack,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
    Int(i32),
    Text(Vec<u8>),
}

impl MetadataValue {
    pub fn byte(value: i8) -> MetadataValue {
        MetadataValue::Byte(value)
    }

    pub fn int(value: i32) -> MetadataValue {
        MetadataValue::Int(value)
    }

    pub fn text(value: &[u8]) -> MetadataValue {
        MetadataValue::Text(value.to_vec())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    entries: Vec<(u8, MetadataValue)>,
}

impl Metadata {
    pub fn new(entries: Vec<(u8, MetadataValue)>) -> Metadata {
        Metadata { entries }
    }

    pub fn byte_at(&self, key: u8) -> Option<i8> {
        self.entries.iter().find(|(k, _)| *k == key).and_then(|(_, v)| match v {
            MetadataValue::Byte(value) => Some(*value),
            _ => None,
        })
    }

    pub fn int_at(&self, key: u8) -> Option<i32> {
        self.entries.iter().find(|(k, _)| *k == key).and_then(|(_, v)| match v {
            MetadataValue::Int(value) => Some(*value),
            _ => None,
        })
    }

    pub fn text_at(&self, key: u8) -> Option<&[u8]> {
        self.entries.iter().find(|(k, _)| *k == key).and_then(|(_, v)| match v {
            MetadataValue::Text(value) => Some(value.as_slice()),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Watched {
    entries: Vec<(u8, MetadataValue)>,
}

impl Watched {
    pub fn add(&mut self, key: u8, value: MetadataValue) {
        self.entries.push((key, value));
    }

    pub fn view(&self) -> Metadata {
        Metadata::new(self.entries.clone())
    }
}

pub struct Tick<'a> {
    pub entities: *mut Entities,
    pub gpa: Gpa,
    pub world_map: &'a mut World,
    pub roster: &'a [*mut Player],
    pub players: Players<'a>,
    pub rand: &'a mut JavaRandom,
}

impl Tick<'_> {
    pub fn player_by_id(&self, id: EntityId) -> Option<*mut Player> {
        for player in self.roster {
            let base = unsafe { &**player };
            if base.base.id == id {
                return Some(*player);
            }
        }
        None
    }
}

pub type Spawn = fn(Gpa, Vec3, &mut JavaRandom) -> AnyResult<*mut Animal>;
pub type TickFn = fn(*mut Animal, Gpa, &World, Players<'_>, &mut JavaRandom) -> AnyResult<()>;
pub type TakeDrops = fn(*mut Animal) -> Option<Drops>;
pub type Store = fn(*mut Animal, Gpa) -> AnyResult<world::nbt::Tag>;
pub type Load = fn(Gpa, &world::nbt::Compound) -> AnyResult<Option<*mut Animal>>;
pub type Destroy = fn(*mut Animal, Gpa);
pub type HurtFn = fn(*mut Animal, &World, i32, Option<Attacker>, &mut JavaRandom) -> bool;
pub type CanSpawnHereFn = fn(*const Animal, &World, i64, &mut JavaRandom) -> bool;
pub type AfterTickFn = for<'a> fn(*mut Animal, Tick<'a>) -> AnyResult<()>;
pub type WatchFn = fn(*const Animal, &mut Watched);
pub type AdoptFn = fn(*mut Animal, &Metadata);

pub struct Type {
    pub name: &'static str,
    pub wire_id: Option<u8>,
    pub monster: bool,
    pub vanishes_on_peaceful: bool,
    pub spawn: Spawn,
    pub tick: TickFn,
    pub take_drops: TakeDrops,
    pub store: Store,
    pub load: Load,
    pub destroy: Destroy,
    pub hurt: HurtFn,
    pub can_spawn_here: CanSpawnHereFn,
    pub after_tick: AfterTickFn,
    pub on_death: AfterTickFn,
    pub watch: WatchFn,
    pub adopt: AdoptFn,
}

fn ignore(_: *mut Animal, _: Tick<'_>) -> AnyResult<()> {
    Ok(())
}

fn watch_nothing(_: *const Animal, _: &mut Watched) {}

fn adopt_nothing(_: *mut Animal, _: &Metadata) {}

fn default_spawn(_: Gpa, _: Vec3, _: &mut JavaRandom) -> AnyResult<*mut Animal> {
    Err(default_error())
}

fn default_tick(
    _: *mut Animal,
    _: Gpa,
    _: &World,
    _: Players<'_>,
    _: &mut JavaRandom,
) -> AnyResult<()> {
    Err(default_error())
}

fn default_take_drops(_: *mut Animal) -> Option<Drops> {
    None
}

fn default_store(_: *mut Animal, _: Gpa) -> AnyResult<world::nbt::Tag> {
    Err(default_error())
}

fn default_load(_: Gpa, _: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    Err(default_error())
}

fn default_destroy(_: *mut Animal, _: Gpa) {}

fn hurt_base(
    animal: *mut Animal,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    unsafe { (&mut *animal).hurt(world_map, amount, source, rand) }
}

fn can_spawn_here_base(
    animal: *const Animal,
    world_map: &World,
    _: i64,
    _: &mut JavaRandom,
) -> bool {
    unsafe { (&*animal).can_spawn_here(world_map) }
}

fn default_error() -> AnyError {
    "mob type not registered in the shim registry".into()
}

pub const DEFAULT_TYPE: Type = Type {
    name: "",
    wire_id: None,
    monster: false,
    vanishes_on_peaceful: false,
    spawn: default_spawn,
    tick: default_tick,
    take_drops: default_take_drops,
    store: default_store,
    load: default_load,
    destroy: default_destroy,
    hurt: hurt_base,
    can_spawn_here: can_spawn_here_base,
    after_tick: ignore,
    on_death: ignore,
    watch: watch_nothing,
    adopt: adopt_nothing,
};

impl Default for Type {
    fn default() -> Type {
        DEFAULT_TYPE
    }
}

pub fn get(_id: Id) -> &'static Type {
    &DEFAULT_TYPE
}

pub const flags_key: u8 = 0;
pub const burning_flag: u8 = 0;

pub fn watch(type_id: Id, animal: *const Animal, out: &mut Watched) {
    let mut flags: i8 = 0;
    if unsafe { &*animal }.fire > 0 {
        flags |= 1 << burning_flag;
    }
    out.add(flags_key, MetadataValue::byte(flags));
    match type_id {
        slime => crate::slime::mob_watch(animal, out),
        wolf => crate::wolf::mob_watch(animal, out),
        _ => {}
    }
}

pub fn adopt(type_id: Id, animal: *mut Animal, metadata: &Metadata) {
    if let Some(flags) = metadata.byte_at(flags_key) {
        unsafe { &mut *animal }.fire = if flags & (1 << burning_flag) != 0 { 1 } else { 0 };
    }
    match type_id {
        slime => crate::slime::mob_adopt(animal, metadata),
        wolf => crate::wolf::mob_adopt(animal, metadata),
        _ => {}
    }
}
