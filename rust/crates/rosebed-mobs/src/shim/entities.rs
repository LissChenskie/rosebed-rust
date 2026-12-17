//! PORT-STUB: adapter for `src/game/Entities.zig`.
//!
//! `rosebed-entities` is the real port, but it depends on `rosebed-mobs`
//! (directly and through `rosebed-animal`/`rosebed-animals`/the monster
//! crates), so this crate cannot depend back on it without a dependency cycle.
//! Its `Entities` also stores that stack's own shim `Animal` values, not this
//! crate's. This keeps the mob list (a type id next to an erased `*mut Animal`,
//! exactly like the Zig original), the particle list and the operations the
//! three ported files call.

use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use rosebed_core::math::Aabb;
use rosebed_core::world::java_random::JavaRandom;

use super::animal::Animal;
use super::entity::Id;
use super::particle::Particle;
use crate::mob;
use crate::shim::{Gpa, MobResult};

/// A mob value that can be adopted into [`Entities`].
///
/// Implementors must be `#[repr(C)]` with `animal: Animal` as their first
/// field: the shim stores only the `*mut Animal` and recovers the concrete
/// type by casting, exactly like Zig's `@fieldParentPtr`.
pub trait MobValue: 'static {
    fn animal(&self) -> &Animal;
    fn animal_mut(&mut self) -> &mut Animal;
}

pub struct MobEntry {
    pub type_id: mob::Id,
    pub animal: *mut Animal,
}

pub struct Entities {
    pub mobs: Vec<MobEntry>,
    pub particles: Vec<Particle>,
    next_entity_id: Id,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities {
            mobs: Vec::new(),
            particles: Vec::new(),
            next_entity_id: 1,
        }
    }
}

impl Entities {
    pub fn take_id(&mut self) -> Id {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn adopt<T: MobValue>(&mut self, gpa: Gpa, type_id: mob::Id, value: T) -> MobResult<()> {
        let id = self.take_id();
        self.adopt_as(gpa, type_id, value, id)
    }

    pub fn adopt_as<T: MobValue>(
        &mut self,
        _gpa: Gpa,
        type_id: mob::Id,
        value: T,
        id: Id,
    ) -> MobResult<()> {
        let raw = Box::into_raw(Box::new(value));
        let animal = unsafe { (*raw).animal_mut() as *mut Animal };
        unsafe {
            (*animal).base.id = id;
        }
        self.mobs.push(MobEntry { type_id, animal });
        Ok(())
    }

    pub fn adopt_mob(
        &mut self,
        gpa: Gpa,
        type_id: mob::Id,
        animal: *mut Animal,
    ) -> MobResult<()> {
        let id = self.take_id();
        self.adopt_mob_as(gpa, type_id, animal, id)
    }

    pub fn adopt_mob_as(
        &mut self,
        _gpa: Gpa,
        type_id: mob::Id,
        animal: *mut Animal,
        id: Id,
    ) -> MobResult<()> {
        unsafe {
            (*animal).base.id = id;
        }
        self.mobs.push(MobEntry { type_id, animal });
        Ok(())
    }

    pub fn remove_mob(&mut self, gpa: Gpa, id: Id) -> bool {
        for index in 0..self.mobs.len() {
            if unsafe { (*self.mobs[index].animal).base.id } != id {
                continue;
            }
            let entry = self.mobs.remove(index);
            (mob::get(entry.type_id).destroy)(entry.animal, gpa);
            return true;
        }
        false
    }

    pub fn count_of(&self, type_id: mob::Id) -> usize {
        self.mobs.iter().filter(|entry| entry.type_id == type_id).count()
    }

    pub fn count_of_in_box(&self, type_id: mob::Id, box_: Aabb) -> usize {
        self.mobs
            .iter()
            .filter(|entry| {
                entry.type_id == type_id
                    && unsafe { (*entry.animal).base.bounding_box().intersects(box_) }
            })
            .count()
    }

    pub fn animal_count(&self) -> usize {
        self.count_of(mob::PIG)
            + self.count_of(mob::SHEEP)
            + self.count_of(mob::COW)
            + self.count_of(mob::CHICKEN)
            + self.count_of(mob::WOLF)
    }

    pub fn of<T: 'static>(&mut self, type_id: mob::Id) -> MobIterator<'_, T> {
        MobIterator {
            entries: self.mobs.iter_mut(),
            type_id,
            _marker: PhantomData,
        }
    }

    pub fn first<T: 'static>(&mut self, type_id: mob::Id) -> Option<MobRef<'_, T>> {
        self.of(type_id).next()
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        for entry in self.mobs.drain(..) {
            (mob::get(entry.type_id).destroy)(entry.animal, gpa);
        }
        self.particles.clear();
    }

    fn spawn_mob(
        &mut self,
        gpa: Gpa,
        type_id: mob::Id,
        position: rosebed_core::math::Vec3,
        rand: &mut JavaRandom,
    ) -> MobResult<*mut Animal> {
        let animal = (mob::get(type_id).spawn)(gpa, position, rand)?;
        let id = self.take_id();
        unsafe {
            (*animal).base.id = id;
        }
        self.mobs.push(MobEntry { type_id, animal });
        Ok(animal)
    }

    pub fn spawn_pig(&mut self, gpa: Gpa, position: rosebed_core::math::Vec3) -> MobResult<()> {
        let mut unused = JavaRandom::new(0);
        self.spawn_mob(gpa, mob::PIG, position, &mut unused).map(|_| ())
    }

    pub fn spawn_squid(
        &mut self,
        gpa: Gpa,
        position: rosebed_core::math::Vec3,
        rand: &mut JavaRandom,
    ) -> MobResult<()> {
        self.spawn_mob(gpa, mob::SQUID, position, rand).map(|_| ())
    }

    pub fn spawn_slime(
        &mut self,
        gpa: Gpa,
        position: rosebed_core::math::Vec3,
        rand: &mut JavaRandom,
    ) -> MobResult<()> {
        self.spawn_mob(gpa, mob::SLIME, position, rand).map(|_| ())
    }
}

pub struct MobRef<'a, T> {
    ptr: *mut T,
    _marker: PhantomData<&'a mut T>,
}

impl<T> Deref for MobRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.ptr }
    }
}

impl<T> DerefMut for MobRef<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
    }
}

pub struct MobIterator<'a, T> {
    entries: std::slice::IterMut<'a, MobEntry>,
    type_id: mob::Id,
    _marker: PhantomData<T>,
}

impl<'a, T: 'static> Iterator for MobIterator<'a, T> {
    type Item = MobRef<'a, T>;

    fn next(&mut self) -> Option<Self::Item> {
        for entry in self.entries.by_ref() {
            if entry.type_id != self.type_id {
                continue;
            }
            return Some(MobRef {
                ptr: entry.animal.cast::<T>(),
                _marker: PhantomData,
            });
        }
        None
    }
}
