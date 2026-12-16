//! PORT-STUB: minimal local stand-in for `src/game/Entities.zig`.
//!
//! `rosebed-entities` is a real port, but its `Entities`/`Mob` are typed
//! against `rosebed-entities`' own `shim::animal::Animal` and `shim::mob::Id`
//! (it depends on `rosebed-core` plus the foundation crates, not on
//! `rosebed-animal`), so it cannot hold this crate's `rosebed-animal` values
//! without forking the entity model.
//!
//! The entity collection is reduced to a list of animal entries. The hooks the
//! mob `afterTick`/`onDeath` callbacks reach are kept as signatures; they do
//! nothing (or return nothing) because no test in this crate drives them.

use crate::shim::animal::Animal;
use crate::shim::mob;
use crate::shim::world::JavaRandom;
use crate::shim::{AnyResult, Gpa};
use rosebed_core::math::Vec3;

pub struct MobEntry {
    pub type_id: mob::Id,
    pub animal: *mut Animal,
}

#[derive(Default)]
pub struct MobList {
    pub items: Vec<MobEntry>,
}

pub struct Entities {
    pub mobs: MobList,
    entries: Vec<MobEntry>,
    cursor: usize,
}

/// PORT-STUB: the type a quarry lookup reports.
#[derive(Clone, Copy, Debug)]
pub struct QuarrySource {
    pub position: Vec3,
    pub mob: u32,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities::new()
    }
}

impl Entities {
    pub fn new() -> Entities {
        Entities { mobs: MobList::default(), entries: Vec::new(), cursor: 0 }
    }

    /// PORT-STUB: yields `*mut T` for every registered mob of the requested
    /// type; the registry is empty until entities are spawned.
    pub fn of<T: MobView>(&mut self, _type_id: mob::Id) -> Of<'_, T> {
        self.entries.clear();
        self.cursor = 0;
        Of { entities: self, _marker: std::marker::PhantomData }
    }

    pub fn quarry_of(&mut self, _source: QuarrySource) -> Option<crate::wolf::Quarry> {
        None
    }

    pub fn spawn_mob(
        &mut self,
        _gpa: Gpa,
        _type_id: mob::Id,
        _position: Vec3,
        _rand: &mut JavaRandom,
    ) -> AnyResult<*mut Animal> {
        Err("Entities.spawnMob is not shimmed".into())
    }

    pub fn spawn_wolf_splash(
        &mut self,
        _gpa: Gpa,
        _position: Vec3,
        _motion: Vec3,
        _rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        Ok(())
    }

    pub fn spawn_slime_landing_particles(
        &mut self,
        _gpa: Gpa,
        _slime: &crate::slime::Slime,
        _rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        Ok(())
    }

    pub fn shoot_fireball(
        &mut self,
        _gpa: Gpa,
        _from: u32,
        _shot: crate::ghast::Shot,
        _rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        Ok(())
    }
}

pub trait MobView: Sized {
    const TYPE_ID: mob::Id;
}

pub struct Of<'a, T: MobView> {
    entities: &'a mut Entities,
    _marker: std::marker::PhantomData<T>,
}

impl<'a, T: MobView> Of<'a, T> {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&'a mut T> {
        // PORT-STUB: no mobs are ever registered in this shim.
        None
    }
}
