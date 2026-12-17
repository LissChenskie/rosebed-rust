//! PORT-STUB: adapter for `src/game/mob.zig`.
//!
//! Everything shareable is the real port: `Id`, the vanilla type ids,
//! `FLAGS_KEY`/`BURNING_FLAG`, `Drops` and the `Metadata`/`Watched` payloads all
//! come from `rosebed-mobs` (which re-exports `rosebed-net`'s metadata types),
//! and every entry's identity (`name`, `wire_id`) is read back from that real
//! registry.
//!
//! Only the function pointers stay local: the real registry's `Type` is typed
//! over `rosebed-mobs`' own `Animal` adapter
//! (`rosebed_mobs::shim::animal::Animal`, itself a `PORT-STUB` for
//! `src/game/entity/Animal.zig`), while these animals embed the real
//! `rosebed_animal::animal::Animal`. `rosebed-animal` depends on
//! `rosebed-mobs`, so the two `Animal` types cannot be unified without a
//! dependency cycle.

pub use rosebed_mobs::mob::{
    BURNING_FLAG, CHICKEN, COW, CREEPER, Drops, FLAGS_KEY, GHAST, GIANT, Id, PIG, PIG_ZOMBIE, SHEEP,
    SKELETON, SLIME, SPIDER, SQUID, WOLF, ZOMBIE,
};
pub use rosebed_mobs::shim::net::{Metadata, MetadataValue, Watched};

use rosebed_animal::animal::{Animal, Players};
use rosebed_core::math::Vec3;
use rosebed_core::world::nbt::{Compound, Tag};

use super::Error;
use super::world::{JavaRandom, World};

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

/// PORT-STUB: the full registry lives in `rosebed-mobs`; this table only
/// dispatches the four animal types this crate ports. Every other id keeps the
/// real registry's identity but resolves to placeholder callbacks, because the
/// real callbacks are typed over a different `Animal` (see the module note).
pub fn get(id: Id) -> Type {
    match id {
        PIG => crate::pig::MOB_TYPE,
        SHEEP => crate::sheep::MOB_TYPE,
        COW => crate::cow::MOB_TYPE,
        CHICKEN => crate::chicken::MOB_TYPE,
        _ => unported_type(id),
    }
}

/// The real registry entry's `name`/`wire_id`, with callbacks that report the
/// type as unported: the bodies of the other mob families live in the crates
/// that own them, over their own `Animal` types.
fn unported_type(id: Id) -> Type {
    let real = rosebed_mobs::mob::get(id);
    Type {
        name: real.name,
        wire_id: real.wire_id,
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

#[cfg(test)]
mod tests {
    use super::*;

    const VANILLA: [Id; 14] = [
        PIG, SHEEP, COW, CHICKEN, SLIME, WOLF, GHAST, CREEPER, SKELETON, SPIDER, ZOMBIE,
        PIG_ZOMBIE, SQUID, GIANT,
    ];

    #[test]
    fn every_entry_keeps_the_real_registrys_name_and_wire_id() {
        for id in VANILLA {
            let real = rosebed_mobs::mob::get(id);
            let local = get(id);
            assert_eq!(real.name, local.name, "id {id} name");
            assert_eq!(real.wire_id, local.wire_id, "id {id} wire id");
        }
    }

    #[test]
    fn an_unported_type_reports_itself_instead_of_pretending_to_spawn() {
        let mut rand = JavaRandom::new(0);
        let unported = get(SLIME);

        assert!((unported.spawn)(Vec3::new(1.0, 2.0, 3.0), &mut rand).is_err());
        assert!((unported.load)(Compound::new()).is_err());
    }

    #[test]
    fn watching_an_unported_type_still_records_the_burning_flag() {
        let mut animal =
            rosebed_animal::animal::spawn(Vec3::ZERO, rosebed_animal::animal::Spec::default());
        animal.fire = 5;

        let mut watched = Watched::default();
        watch(SLIME, &animal, &mut watched);

        assert_eq!(1, watched.view().byte_at(FLAGS_KEY).unwrap());
    }
}
