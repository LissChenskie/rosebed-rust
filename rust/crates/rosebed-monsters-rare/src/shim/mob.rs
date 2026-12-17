//! Adapter over the real `rosebed-mobs` registry.
//!
//! The mob ids, `Drops` and the metadata payloads are the real ports
//! (`rosebed-mobs` + `rosebed-net`). `Type`/`Tick` stay local:
//!
//! PORT-STUB: `rosebed_mobs::mob::Type` types every callback against
//! `rosebed_mobs::shim::animal::Animal`, that crate's own reduced animal
//! adapter (it does not depend on `rosebed-animal`), while this crate runs on
//! the real `rosebed_animal::animal::Animal`; the payload shapes differ too
//! (`Metadata`/`Compound` by value there, by reference here). Adopting the
//! real registry would fork the entity model, so only the
//! registry-independent pieces are re-exported and the callback table stays
//! here with the same shape as the Zig original. [`get`] registers exactly the
//! six monster types this crate hosts (Ghast, Giant, PigZombie, Slime, Squid,
//! Wolf); every other vanilla id falls back to [`DEFAULT_TYPE`].

use rosebed_core::math::Vec3;

use crate::shim::animal::{Animal, Attacker, EntityId, Players};
use crate::shim::entities::Entities;
use crate::shim::gpa::Gpa;
use crate::shim::player::Player;
use crate::shim::world::{self, JavaRandom, World};
use crate::shim::AnyResult;

pub use rosebed_mobs::mob::{
    BURNING_FLAG as burning_flag, CAPACITY, CHICKEN as chicken, COW as cow, CREEPER as creeper,
    Drops, FLAGS_KEY as flags_key, GHAST as ghast, GIANT as giant, Id, PIG as pig,
    PIG_ZOMBIE as pig_zombie, SHEEP as sheep, SKELETON as skeleton, SLIME as slime,
    SPIDER as spider, SQUID as squid, WOLF as wolf, ZOMBIE as zombie,
};
pub use rosebed_mobs::shim::net::{
    MAX_METADATA_TEXT, METADATA_END, Metadata, MetadataEntry, MetadataKind, MetadataValue, Watched,
};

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

fn default_error() -> crate::shim::AnyError {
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

pub fn get(id: Id) -> &'static Type {
    match id {
        ghast => &crate::ghast::mob_type,
        giant => &crate::giant::mob_type,
        pig_zombie => &crate::pig_zombie::mob_type,
        slime => &crate::slime::mob_type,
        squid => &crate::squid::mob_type,
        wolf => &crate::wolf::mob_type,
        _ => &DEFAULT_TYPE,
    }
}

pub fn watch(type_id: Id, animal: *const Animal, out: &mut Watched) {
    let mut flags: i8 = 0;
    if unsafe { &*animal }.fire > 0 {
        flags |= 1 << burning_flag;
    }
    out.add(flags_key, MetadataValue::Byte(flags));
    (get(type_id).watch)(animal, out);
}

pub fn adopt(type_id: Id, animal: *mut Animal, metadata: &Metadata) {
    if let Some(flags) = metadata.byte_at(flags_key) {
        unsafe { &mut *animal }.fire = if flags & (1 << burning_flag) != 0 { 1 } else { 0 };
    }
    (get(type_id).adopt)(animal, metadata);
}
