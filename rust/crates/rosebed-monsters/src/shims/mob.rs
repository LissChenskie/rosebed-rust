//! PORT-STUB: minimal stand-in for `src/game/mob.zig`.
//!
//! Keeps the `Type` table shape, the watched-metadata helpers and the mob
//! entity trait. The Zig table stores function pointers over `*Animal`; Rust
//! uses a trait object (`Box<dyn MobEntity>`) instead, since the owning mob
//! cannot be recovered from an embedded `Animal` without `@fieldParentPtr`.
//! `rosebed-mobs` is the real port of `mob.zig`, but its registry is bound to
//! its own `shim::animal::Animal` (with that shim's `Players`, `PlayerView`
//! and `Attacker`) rather than this crate's local `Animal` adapter; its `Tick`
//! roster is also `&[&Player]`, while the monster attack path needs
//! `&mut Player`. Adopting it would mean moving all four monsters onto that
//! stack.

use std::any::Any;

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shims::animal::{Animal, Attacker, Players};
use crate::shims::entities::Entities;
use crate::shims::entity;
use crate::shims::player::Player;
use crate::shims::world::{Stack, World};
pub use rosebed_net::packet::{Metadata, MetadataValue, Watched};

pub const FLAGS_KEY: u8 = 0;
pub const BURNING_FLAG: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub stack: Stack,
}

pub struct Tick<'a> {
    pub entities: &'a mut Entities,
    pub world_map: &'a mut World,
    pub roster: &'a mut [Player],
    pub players: Players<'a>,
    pub rand: &'a mut JavaRandom,
}

impl Tick<'_> {
    pub fn player_by_id(&mut self, id: entity::Id) -> Option<&mut Player> {
        self.roster.iter_mut().find(|player| player.base.id == id)
    }
}

pub fn watch_burning(animal: &Animal, out: &mut Watched) {
    let mut flags: i8 = 0;
    if animal.fire > 0 {
        flags |= 1 << BURNING_FLAG;
    }
    out.add(FLAGS_KEY, MetadataValue::Byte(flags));
}

pub fn adopt_burning(animal: &mut Animal, metadata: &Metadata) {
    if let Some(flags) = metadata.byte_at(FLAGS_KEY) {
        animal.fire = if flags & (1 << BURNING_FLAG) != 0 {
            1
        } else {
            0
        };
    }
}

pub type Id = u16;
pub const CAPACITY: usize = 64;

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

/// The mob-side interface the `Type` table dispatches to.
pub trait MobEntity: Any {
    fn animal(&self) -> &Animal;
    fn animal_mut(&mut self) -> &mut Animal;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    fn tick(
        &mut self,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> Result<(), ()>;
    fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool;
    fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool;
    fn take_drops(&mut self) -> Option<Drops>;

    fn store(&self) -> Tag {
        Tag::End
    }

    fn after_tick(&mut self, _context: Tick<'_>) -> Result<(), ()> {
        Ok(())
    }

    fn on_death(&mut self, _context: Tick<'_>) -> Result<(), ()> {
        Ok(())
    }

    fn watch(&self, out: &mut Watched) {
        watch_burning(self.animal(), out);
    }

    fn adopt(&mut self, metadata: &Metadata) {
        adopt_burning(self.animal_mut(), metadata);
    }

    fn spawn_at(position: Vec3, rand: &mut JavaRandom) -> Self
    where
        Self: Sized;
    fn load_from(compound: &Compound) -> Option<Self>
    where
        Self: Sized;
}

pub struct Type {
    pub name: &'static [u8],
    pub wire_id: Option<u8>,
    pub monster: bool,
    pub vanishes_on_peaceful: bool,
    pub spawn: fn(Vec3, &mut JavaRandom) -> Box<dyn MobEntity>,
    pub tick: fn(&mut dyn MobEntity, &World, Players<'_>, &mut JavaRandom) -> Result<(), ()>,
    pub take_drops: fn(&mut dyn MobEntity) -> Option<Drops>,
    pub store: fn(&dyn MobEntity) -> Tag,
    pub load: fn(&Compound) -> Option<Box<dyn MobEntity>>,
    pub destroy: fn(Box<dyn MobEntity>),
    pub hurt: fn(&mut dyn MobEntity, &World, i32, Option<Attacker>, &mut JavaRandom) -> bool,
    pub can_spawn_here: fn(&dyn MobEntity, &World, i64, &mut JavaRandom) -> bool,
    pub after_tick: fn(&mut dyn MobEntity, Tick<'_>) -> Result<(), ()>,
    pub on_death: fn(&mut dyn MobEntity, Tick<'_>) -> Result<(), ()>,
    pub watch: fn(&dyn MobEntity, &mut Watched),
    pub adopt: fn(&mut dyn MobEntity, &Metadata),
}

impl Type {
    pub const fn of<T: MobEntity + 'static>(
        name: &'static [u8],
        wire_id: Option<u8>,
        monster: bool,
        vanishes_on_peaceful: bool,
    ) -> Type {
        Type {
            name,
            wire_id,
            monster,
            vanishes_on_peaceful,
            spawn: spawn_of::<T>,
            tick: tick_of::<T>,
            take_drops: take_drops_of::<T>,
            store: store_of::<T>,
            load: load_of::<T>,
            destroy: destroy,
            hurt: hurt_of::<T>,
            can_spawn_here: can_spawn_here_of::<T>,
            after_tick: after_tick_of::<T>,
            on_death: on_death_of::<T>,
            watch: watch_of::<T>,
            adopt: adopt_of::<T>,
        }
    }
}

fn downcast<T: MobEntity + 'static>(entity: &dyn MobEntity) -> &T {
    entity
        .as_any()
        .downcast_ref::<T>()
        .expect("mob type mismatch")
}

fn downcast_mut<T: MobEntity + 'static>(entity: &mut dyn MobEntity) -> &mut T {
    entity
        .as_any_mut()
        .downcast_mut::<T>()
        .expect("mob type mismatch")
}

fn spawn_of<T: MobEntity + 'static>(position: Vec3, rand: &mut JavaRandom) -> Box<dyn MobEntity> {
    Box::new(T::spawn_at(position, rand))
}

fn tick_of<T: MobEntity + 'static>(
    entity: &mut dyn MobEntity,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> Result<(), ()> {
    downcast_mut::<T>(entity).tick(world_map, players, rand)
}

fn take_drops_of<T: MobEntity + 'static>(entity: &mut dyn MobEntity) -> Option<Drops> {
    downcast_mut::<T>(entity).take_drops()
}

fn store_of<T: MobEntity + 'static>(entity: &dyn MobEntity) -> Tag {
    downcast::<T>(entity).store()
}

fn load_of<T: MobEntity + 'static>(compound: &Compound) -> Option<Box<dyn MobEntity>> {
    T::load_from(compound).map(|entity| Box::new(entity) as Box<dyn MobEntity>)
}

fn destroy(_entity: Box<dyn MobEntity>) {}

fn hurt_of<T: MobEntity + 'static>(
    entity: &mut dyn MobEntity,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    downcast_mut::<T>(entity).hurt(world_map, amount, source, rand)
}

fn can_spawn_here_of<T: MobEntity + 'static>(
    entity: &dyn MobEntity,
    world_map: &World,
    _difficulty: i64,
    rand: &mut JavaRandom,
) -> bool {
    downcast::<T>(entity).can_spawn_here(world_map, rand)
}

fn after_tick_of<T: MobEntity + 'static>(
    entity: &mut dyn MobEntity,
    context: Tick<'_>,
) -> Result<(), ()> {
    downcast_mut::<T>(entity).after_tick(context)
}

fn on_death_of<T: MobEntity + 'static>(
    entity: &mut dyn MobEntity,
    context: Tick<'_>,
) -> Result<(), ()> {
    downcast_mut::<T>(entity).on_death(context)
}

fn watch_of<T: MobEntity + 'static>(entity: &dyn MobEntity, out: &mut Watched) {
    downcast::<T>(entity).watch(out);
}

fn adopt_of<T: MobEntity + 'static>(entity: &mut dyn MobEntity, metadata: &Metadata) {
    downcast_mut::<T>(entity).adopt(metadata);
}
