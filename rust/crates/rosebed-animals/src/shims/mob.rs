//! PORT-STUB: minimal extraction of `src/game/mob.zig` covering exactly what
//! `Chicken`, `Cow`, `Pig` and `Sheep` use: the `Type` registration table, the
//! watched-metadata helpers and the drop bundle.
//!
//! The registry only knows the four animal types this crate ports; every
//! other vanilla mob resolves to an "unported" entry. `Watched`/`Metadata`
//! mirror `src/net/packet.zig`'s shapes, with only the `byte` value variant
//! kept because that is all the animal modules watch.

use rosebed_core::math::Vec3;
use rosebed_core::world::nbt::{Compound, Tag};

use super::Error;
use super::animal::{Animal, Players};
use super::world::{self, JavaRandom, World};

pub type Id = u16;

// The vanilla ids from `mob.zig` (kept so `find`/`byWireId` stay meaningful).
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

pub const FLAGS_KEY: u8 = 0;
pub const BURNING_FLAG: u8 = 0;

/// A mob's drops: a count and the stack template to hand out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub stack: world::Stack,
}

/// PORT-STUB: the `Metadata.Value` union reduced to the `byte` variant the
/// animal modules use. Zig's keys are `u5`; they are `u8` here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetadataEntry {
    pub key: u8,
    pub value: MetadataValue,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub entries: Vec<MetadataEntry>,
}

impl Metadata {
    pub fn find(&self, key: u8) -> Option<MetadataValue> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.value)
    }

    pub fn byte_at(&self, key: u8) -> Option<i8> {
        match self.find(key)? {
            MetadataValue::Byte(raw) => Some(raw),
        }
    }
}

/// Fixed-capacity metadata builder. The original's `view` borrows; the Rust
/// shim clones into an owned `Metadata`.
#[derive(Clone, Debug, Default)]
pub struct Watched {
    entries: Vec<MetadataEntry>,
}

impl Watched {
    pub const MAX_WATCHED: usize = 32;

    pub fn add(&mut self, key: u8, value: MetadataValue) {
        assert!(self.entries.len() < Self::MAX_WATCHED);
        self.entries.push(MetadataEntry { key, value });
    }

    pub fn view(&self) -> Metadata {
        Metadata {
            entries: self.entries.clone(),
        }
    }
}

pub type SpawnFn = fn(Vec3, &mut JavaRandom) -> Result<*mut Animal, Error>;
pub type TickFn = fn(&mut Animal, &World, Players, &mut JavaRandom) -> Result<(), Error>;
pub type TakeDropsFn = fn(&mut Animal) -> Option<Drops>;
pub type StoreFn = fn(&mut Animal) -> Result<Tag, Error>;
pub type LoadFn = fn(Compound) -> Result<Option<*mut Animal>, Error>;
pub type DestroyFn = fn(*mut Animal);
pub type WatchFn = fn(&Animal, &mut Watched);
pub type AdoptFn = fn(&mut Animal, Metadata);

/// PORT-STUB: subset of `Mob.Type`. Fields no animal module sets (`monster`,
/// `vanishes_on_peaceful`, `hurt`, `canSpawnHere`, `afterTick`, `onDeath`) are
/// omitted.
#[derive(Clone, Copy)]
pub struct Type {
    pub name: &'static str,
    pub wire_id: Option<u8>,
    pub spawn: SpawnFn,
    pub tick: TickFn,
    pub take_drops: TakeDropsFn,
    pub store: StoreFn,
    pub load: LoadFn,
    pub destroy: DestroyFn,
    pub watch: WatchFn,
    pub adopt: AdoptFn,
}

pub fn watch_nothing(_animal: &Animal, _out: &mut Watched) {}

pub fn adopt_nothing(_animal: &mut Animal, _metadata: Metadata) {}

pub fn watch(type_id: Id, animal: &Animal, out: &mut Watched) {
    let mut flags: i8 = 0;
    if animal.fire > 0 {
        flags |= 1i8 << BURNING_FLAG;
    }
    out.add(FLAGS_KEY, MetadataValue::Byte(flags));
    (get(type_id).watch)(animal, out);
}

pub fn adopt(type_id: Id, animal: &mut Animal, metadata: Metadata) {
    if let Some(flags) = metadata.byte_at(FLAGS_KEY) {
        animal.fire = if flags & (1i8 << BURNING_FLAG) != 0 {
            1
        } else {
            0
        };
    }
    (get(type_id).adopt)(animal, metadata);
}

/// PORT-STUB: the full registry is in `mob.zig`; only the animal types this
/// crate ports are registered, and the rest resolve to a no-op entry. The
/// original returns `*const Type`; the shim's `Type` is `Copy`, so it is
/// returned by value.
pub fn get(id: Id) -> Type {
    match id {
        PIG => crate::pig::MOB_TYPE,
        SHEEP => crate::sheep::MOB_TYPE,
        COW => crate::cow::MOB_TYPE,
        CHICKEN => crate::chicken::MOB_TYPE,
        _ => unported_type(),
    }
}

fn unported_type() -> Type {
    Type {
        name: "",
        wire_id: None,
        spawn: unported_spawn,
        tick: unported_tick,
        take_drops: unported_take_drops,
        store: unported_store,
        load: unported_load,
        destroy: unported_destroy,
        watch: watch_nothing,
        adopt: adopt_nothing,
    }
}

fn unported_spawn(_position: Vec3, _rand: &mut JavaRandom) -> Result<*mut Animal, Error> {
    Err("mob type not ported".into())
}

fn unported_tick(
    _animal: &mut Animal,
    _world_map: &World,
    _players: Players,
    _rand: &mut JavaRandom,
) -> Result<(), Error> {
    Err("mob type not ported".into())
}

fn unported_take_drops(_animal: &mut Animal) -> Option<Drops> {
    None
}

fn unported_store(_animal: &mut Animal) -> Result<Tag, Error> {
    Err("mob type not ported".into())
}

fn unported_load(_entity: Compound) -> Result<Option<*mut Animal>, Error> {
    Err("mob type not ported".into())
}

fn unported_destroy(_animal: *mut Animal) {}
