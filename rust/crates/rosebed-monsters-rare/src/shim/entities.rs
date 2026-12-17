//! Adapter for `src/game/Entities.zig` over this crate's monster types.
//!
//! PORT-STUB: `rosebed-entities` is the real port, but it depends on this
//! crate (`rosebed-monsters-rare` registers the ghast shot), so depending back
//! on it here would be a dependency cycle. Its `Entities`/`Mob` are also typed
//! against `rosebed-entities`' own shim surface: `shim::animal::Animal` is a
//! wrapper around the real `rosebed_animal::animal::Animal` that adds the
//! Sheep state its manager reads, and its `PlayerView`/`Players` carry an
//! owned player name rather than this crate's roster views.
//!
//! The collection keeps the animal entries plus the hooks the six monsters
//! reach, ported from the Zig source with the real workspace ports
//! (`rosebed-entity-fx` for particles, `rosebed-projectiles` for fireballs).

use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_entity::entity::Id as EntityId;
use rosebed_entity_fx::particle;
use rosebed_projectiles::fireball;

use crate::shim::animal::{Animal, Attacker};
use crate::shim::mob;
use crate::shim::world::JavaRandom;
use crate::shim::{AnyResult, Gpa};

#[derive(Clone, Copy, Debug)]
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
    pub particles: Vec<particle::Particle>,
    pub fireballs: Vec<fireball::Fireball>,
    next_entity_id: EntityId,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities::new()
    }
}

impl Drop for Entities {
    fn drop(&mut self) {
        self.deinit();
    }
}

impl Entities {
    pub fn new() -> Entities {
        Entities {
            mobs: MobList::default(),
            particles: Vec::new(),
            fireballs: Vec::new(),
            next_entity_id: 1,
        }
    }

    /// `Entities.deinit`: the mob bodies were handed over by `spawn`/`adopt`,
    /// so the entry that owns each one destroys it exactly like the Zig list.
    pub fn deinit(&mut self) {
        for entry in self.mobs.items.drain(..) {
            (mob::get(entry.type_id).destroy)(entry.animal, Gpa::global);
        }
        self.particles.clear();
        self.fireballs.clear();
    }

    pub fn take_id(&mut self) -> EntityId {
        let id = self.next_entity_id;
        self.next_entity_id = self.next_entity_id.wrapping_add(1);
        id
    }

    /// `Entities.of`: a cursor over the registered mobs of one type. Zig
    /// recovers the concrete body with `@fieldParentPtr("animal", ...)`; every
    /// [`MobView`] body keeps its `Animal` as the first field, so the pointer
    /// is the same address.
    pub fn of<T: MobView>(&self, _type_id: mob::Id) -> Of<'_, T> {
        Of {
            entries: &self.mobs.items,
            cursor: 0,
            _marker: std::marker::PhantomData,
        }
    }

    /// `Entities.quarryOf`: the attacker a wolf pack should defend against.
    pub fn quarry_of(&self, source: Option<Attacker>) -> Option<crate::wolf::Quarry> {
        let from = source?;
        if from.player != crate::shim::animal::no_id {
            return Some(crate::wolf::Quarry::Player(from.player));
        }
        let entry = self
            .mobs
            .items
            .iter()
            .find(|entry| unsafe { (*entry.animal).base.id } == from.mob)?;
        Some(crate::wolf::Quarry::Mob {
            type_id: entry.type_id,
            animal: entry.animal,
        })
    }

    pub fn spawn_mob(
        &mut self,
        gpa: Gpa,
        type_id: mob::Id,
        position: Vec3,
        rand: &mut JavaRandom,
    ) -> AnyResult<*mut Animal> {
        let animal = (mob::get(type_id).spawn)(gpa, position, rand)?;
        // SAFETY: `spawn` hands back a fresh heap allocation owned by the entry.
        unsafe {
            (*animal).base.id = self.take_id();
        }
        self.mobs.items.push(MobEntry { type_id, animal });
        Ok(animal)
    }

    pub fn spawn_wolf_splash(
        &mut self,
        _gpa: Gpa,
        position: Vec3,
        motion: Vec3,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.particles
            .push(particle::spawn_splash(position, motion, rand));
        Ok(())
    }

    pub fn spawn_slime_landing_particles(
        &mut self,
        _gpa: Gpa,
        slime: &crate::slime::Slime,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        let size: f32 = slime.size as f32;
        let floor = slime.animal.base.bounding_box().min_y;

        for _ in 0..slime.size as usize * crate::slime::particles_per_size {
            let angle = rand.next_float() * std::f32::consts::PI * 2.0;
            let spread = rand.next_float() * 0.5 + 0.5;
            let dx = util::sin(angle) * size * 0.5 * spread;
            let dz = util::cos(angle) * size * 0.5 * spread;

            self.particles.push(particle::spawn_slime(
                Vec3::new(
                    slime.animal.base.position.x + dx as f64,
                    floor,
                    slime.animal.base.position.z + dz as f64,
                ),
                rand,
            ));
        }
        Ok(())
    }

    pub fn shoot_fireball(
        &mut self,
        _gpa: Gpa,
        from: EntityId,
        shot: crate::ghast::Shot,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.fireballs
            .push(fireball::shot_by(shot.from, from, shot.toward, rand));
        Ok(())
    }
}

/// A mob body whose first field is its [`Animal`], the Rust analogue of the
/// Zig `@fieldParentPtr("animal", ...)` contract.
pub trait MobView: Sized {
    const TYPE_ID: mob::Id;
}

pub struct Of<'a, T: MobView> {
    entries: &'a [MobEntry],
    cursor: usize,
    _marker: std::marker::PhantomData<T>,
}

impl<'a, T: MobView> Of<'a, T> {
    /// The Rust analogue of Zig's `?*T`: a raw pointer, so a caller that is
    /// itself one of the registered mobs can compare bodies before forming a
    /// reference.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<*mut T> {
        while self.cursor < self.entries.len() {
            let type_id = self.entries[self.cursor].type_id;
            let animal = self.entries[self.cursor].animal;
            self.cursor += 1;
            if type_id != T::TYPE_ID {
                continue;
            }
            // SAFETY: the entry owns a live allocation for as long as it is
            // listed, and `MobView` requires `T`'s `Animal` to be its first
            // field, so the cast is the `@fieldParentPtr` address.
            return Some(animal.cast::<T>());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::animal::no_id;

    fn destroy_all(entities: &mut Entities, gpa: Gpa) {
        for entry in entities.mobs.items.drain(..) {
            (mob::get(entry.type_id).destroy)(entry.animal, gpa);
        }
    }

    #[test]
    fn the_mob_cursor_walks_only_the_entries_of_the_requested_type() {
        let gpa = Gpa::global;
        let mut rand = JavaRandom::new(0);
        let mut entities = Entities::new();

        let wolf = entities
            .spawn_mob(gpa, mob::wolf, Vec3::new(0.0, 0.0, 0.0), &mut rand)
            .unwrap();
        let squid = entities
            .spawn_mob(gpa, mob::squid, Vec3::new(1.0, 0.0, 0.0), &mut rand)
            .unwrap();

        let mut pack = entities.of::<crate::wolf::Wolf>(mob::wolf);
        assert_eq!(Some(wolf.cast::<crate::wolf::Wolf>()), pack.next());
        assert!(pack.next().is_none());

        let mut sea = entities.of::<crate::squid::Squid>(mob::squid);
        assert_eq!(Some(squid.cast::<crate::squid::Squid>()), sea.next());
        assert!(sea.next().is_none());

        destroy_all(&mut entities, gpa);
    }

    #[test]
    fn spawning_stamps_a_fresh_entity_id_on_each_mob() {
        let gpa = Gpa::global;
        let mut rand = JavaRandom::new(0);
        let mut entities = Entities::new();

        let first = entities
            .spawn_mob(gpa, mob::wolf, Vec3::new(0.0, 0.0, 0.0), &mut rand)
            .unwrap();
        let second = entities
            .spawn_mob(gpa, mob::wolf, Vec3::new(1.0, 0.0, 0.0), &mut rand)
            .unwrap();

        let first_id = unsafe { (*first).base.id };
        let second_id = unsafe { (*second).base.id };
        assert_ne!(no_id, first_id);
        assert_ne!(first_id, second_id);

        destroy_all(&mut entities, gpa);
    }

    #[test]
    fn a_quarry_lookup_reports_the_player_or_the_registered_mob_that_struck() {
        let gpa = Gpa::global;
        let mut rand = JavaRandom::new(0);
        let mut entities = Entities::new();

        let wolf = entities
            .spawn_mob(gpa, mob::wolf, Vec3::new(0.0, 0.0, 0.0), &mut rand)
            .unwrap();
        let id = unsafe { (*wolf).base.id };

        assert!(matches!(
            entities.quarry_of(Some(Attacker { player: 7, ..Attacker::default() })),
            Some(crate::wolf::Quarry::Player(7))
        ));

        match entities.quarry_of(Some(Attacker { mob: id, ..Attacker::default() })) {
            Some(crate::wolf::Quarry::Mob { type_id, animal }) => {
                assert_eq!(mob::wolf, type_id);
                assert_eq!(wolf, animal);
            }
            _ => panic!("expected the registered mob"),
        }

        assert!(entities.quarry_of(Some(Attacker::default())).is_none());
        assert!(entities.quarry_of(None).is_none());

        destroy_all(&mut entities, gpa);
    }

    #[test]
    fn fireballs_and_splash_particles_land_in_the_entity_lists() {
        let gpa = Gpa::global;
        let mut rand = JavaRandom::new(0);
        let mut entities = Entities::new();

        entities
            .shoot_fireball(
                gpa,
                3,
                crate::ghast::Shot { from: Vec3::ZERO, toward: Vec3::new(0.0, 0.0, 1.0) },
                &mut rand,
            )
            .unwrap();
        assert_eq!(1, entities.fireballs.len());

        entities
            .spawn_wolf_splash(gpa, Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO, &mut rand)
            .unwrap();
        assert_eq!(1, entities.particles.len());
    }
}
