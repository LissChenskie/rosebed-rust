//! Port of `src/game/mob_spawner.zig`: ticking the mob spawner blocks.
//!
//! Rust adaptations:
//! - `std.mem.Allocator` is the zero-sized [`Gpa`].
//! - `Context` is passed by `&mut`, and helper functions take the entity list
//!   and RNG they use instead of the whole context, since Rust's borrow checker
//!   cannot alias the fields the Zig code reaches through pointers.
//! - `tickAll` clones each spawner state out of the world map before ticking
//!   it and writes it back; Zig mutates the map's value through a pointer.
//! - the `errdefer if (!adopted)` around a spawn is a [`SpawnGuard`].

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::mob;
use crate::shim::animal::{Animal, Players};
use crate::shim::entities::Entities;
use crate::shim::particle;
use crate::shim::world::mob_spawner::{self, MobSpawner};
use crate::shim::world::World;
use crate::shim::{Gpa, MobResult};

pub const PLAYER_RANGE: f64 = 16.0;
pub const ATTEMPTS: usize = 4;
pub const CROWD_LIMIT: usize = 6;
pub const CROWD_REACH_X: f64 = 8.0;
pub const CROWD_REACH_Y: f64 = 4.0;
pub const SPREAD: f64 = 4.0;
pub const LIFT_SPREAD: i32 = 3;
pub const BURST_PARTICLES: usize = 20;
pub const BURST_REACH: f64 = 2.0;
pub const EXPLOSION_PARTICLES: usize = 20;
pub const EXPLOSION_DRIFT: f64 = 0.02;
pub const EXPLOSION_STRETCH: f64 = 10.0;

pub struct Context<'a> {
    pub gpa: Gpa,
    pub entities: &'a mut Entities,
    pub world_map: &'a mut World,
    pub players: Players<'a>,
    pub world_seed: i64,
    pub rand: &'a mut JavaRandom,
}

pub fn tick_all(context: &mut Context<'_>) -> MobResult<()> {
    for pos in context.world_map.mob_spawners.keys().copied().collect::<Vec<_>>() {
        let Some(mut state) = context.world_map.mob_spawner_at(pos).cloned() else {
            continue;
        };
        tick(context, pos, &mut state)?;
        if let Some(slot) = context.world_map.mob_spawner_at(pos) {
            *slot = state;
        }
    }
    Ok(())
}

pub fn tick(context: &mut Context<'_>, pos: BlockPos, state: &mut MobSpawner) -> MobResult<()> {
    state.prev_yaw = state.yaw;
    if context.players.closest_to(pos.center(), PLAYER_RANGE).is_none() {
        return Ok(());
    }

    let entities = &mut *context.entities;
    let rand = &mut *context.rand;

    let at = Vec3::new(
        pos.x as f64 + rand.next_float() as f64,
        pos.y as f64 + rand.next_float() as f64,
        pos.z as f64 + rand.next_float() as f64,
    );
    smoke_and_flame(entities, rand, at)?;

    state.yaw +=
        mob_spawner::SPIN_NUMERATOR / (state.delay as f64 + mob_spawner::SPIN_DENOMINATOR);
    while state.yaw > 360.0 {
        state.yaw -= 360.0;
        state.prev_yaw -= 360.0;
    }

    if state.delay == mob_spawner::IDLE_DELAY {
        rewind(state, rand);
    }
    if state.delay > 0 {
        state.delay -= 1;
        return Ok(());
    }

    let Some(type_id) = mob::find(std::str::from_utf8(state.mob_name()).unwrap_or("")) else {
        return Ok(());
    };

    for _ in 0..ATTEMPTS {
        let kind = mob::get(type_id);
        let animal = (kind.spawn)(context.gpa, Vec3::new(0.0, 0.0, 0.0), rand)?;
        let mut guard = SpawnGuard::new(animal, type_id, context.gpa);

        if entities.count_of_in_box(type_id, crowd_box(pos)) >= CROWD_LIMIT {
            drop(guard);
            rewind(state, rand);
            return Ok(());
        }

        unsafe {
            (*animal).place_at(Vec3::new(
                pos.x as f64 + (rand.next_double() - rand.next_double()) * SPREAD,
                (pos.y + rand.next_int_bound(LIFT_SPREAD) - 1) as f64,
                pos.z as f64 + (rand.next_double() - rand.next_double()) * SPREAD,
            ));
            (*animal).face_yaw(rand.next_float() * 360.0);
        }

        if !(kind.can_spawn_here)(animal, &*context.world_map, context.world_seed, rand) {
            drop(guard);
            continue;
        }

        entities.adopt_mob(context.gpa, type_id, animal)?;
        guard.disarm();

        for _ in 0..BURST_PARTICLES {
            let at = Vec3::new(
                pos.x as f64 + 0.5 + (rand.next_float() as f64 - 0.5) * BURST_REACH,
                pos.y as f64 + 0.5 + (rand.next_float() as f64 - 0.5) * BURST_REACH,
                pos.z as f64 + 0.5 + (rand.next_float() as f64 - 0.5) * BURST_REACH,
            );
            smoke_and_flame(entities, rand, at)?;
        }
        explode(entities, rand, unsafe { &*animal })?;
        rewind(state, rand);
    }
    Ok(())
}

fn crowd_box(pos: BlockPos) -> rosebed_core::math::Aabb {
    let box_: rosebed_core::math::Aabb = rosebed_core::math::Aabb::new(
        pos.x as f64,
        pos.y as f64,
        pos.z as f64,
        pos.x as f64 + 1.0,
        pos.y as f64 + 1.0,
        pos.z as f64 + 1.0,
    );
    box_.expand(CROWD_REACH_X, CROWD_REACH_Y, CROWD_REACH_X)
}

fn rewind(state: &mut MobSpawner, rand: &mut JavaRandom) {
    state.delay = mob_spawner::DELAY_FLOOR + rand.next_int_bound(mob_spawner::DELAY_SPREAD);
}

fn smoke_and_flame(entities: &mut Entities, rand: &mut JavaRandom, at: Vec3) -> MobResult<()> {
    let still = Vec3::new(0.0, 0.0, 0.0);
    entities
        .particles
        .push(particle::spawn_smoke(at, still, rand));
    entities
        .particles
        .push(particle::spawn_flame(at, still, rand));
    Ok(())
}

fn explode(entities: &mut Entities, rand: &mut JavaRandom, animal: &Animal) -> MobResult<()> {
    let at = animal.base.position;

    for _ in 0..EXPLOSION_PARTICLES {
        let drift = Vec3::new(
            rand.next_gaussian() * EXPLOSION_DRIFT,
            rand.next_gaussian() * EXPLOSION_DRIFT,
            rand.next_gaussian() * EXPLOSION_DRIFT,
        );
        let spot = Vec3::new(
            at.x + rand.next_float() as f64 * animal.base.width * 2.0
                - animal.base.width
                - drift.x * EXPLOSION_STRETCH,
            at.y + rand.next_float() as f64 * animal.base.height - drift.y * EXPLOSION_STRETCH,
            at.z + rand.next_float() as f64 * animal.base.width * 2.0
                - animal.base.width
                - drift.z * EXPLOSION_STRETCH,
        );
        entities
            .particles
            .push(particle::spawn_explode(spot, drift, rand));
    }
    Ok(())
}

/// Rust stand-in for `errdefer if (!adopted) destroy(animal)`.
struct SpawnGuard {
    animal: *mut Animal,
    type_id: mob::Id,
    gpa: Gpa,
    armed: bool,
}

impl SpawnGuard {
    fn new(animal: *mut Animal, type_id: mob::Id, gpa: Gpa) -> SpawnGuard {
        SpawnGuard {
            animal,
            type_id,
            gpa,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for SpawnGuard {
    fn drop(&mut self) {
        if self.armed {
            (mob::get(self.type_id).destroy)(self.animal, self.gpa);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::animal::PlayerView;
    use crate::shim::world::{Block, WIDTH, light, testing};
    use crate::shim::GPA;

    fn spawner_world(_gpa: Gpa, mob_name: &str) -> MobResult<World> {
        let mut w = testing::flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    chunk.set_block(x, 8, z, Block::stone);
                }
            }
        }
        light::relight_chunk(&mut w, 0, 0);

        w.set_block(BlockPos::new(8, 1, 8), Block::mob_spawner);
        w.add_mob_spawner(BlockPos::new(8, 1, 8))
            .set_mob_name(mob_name.as_bytes());
        Ok(w)
    }

    fn test_context<'a>(
        gpa: Gpa,
        entities: &'a mut Entities,
        world_map: &'a mut World,
        watcher: &'a PlayerView,
        rand: &'a mut JavaRandom,
    ) -> Context<'a> {
        Context {
            gpa,
            entities,
            world_map,
            players: Players::one(watcher),
            world_seed: 1,
            rand,
        }
    }

    fn watcher_at(x: f64, z: f64) -> PlayerView {
        PlayerView {
            id: 1,
            position: Vec3::new(x, 1.0, z),
            eye_height: 1.62,
            alive: true,
        }
    }

    #[test]
    fn a_spawner_with_nobody_watching_never_counts_down() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(3);

        let far = watcher_at(200.5, 200.5);
        let pos = BlockPos::new(8, 1, 8);
        let before = w.mob_spawner_at(pos).unwrap().delay;

        for _ in 0..200 {
            tick_all(&mut Context {
                gpa,
                entities: &mut entities,
                world_map: &mut w,
                players: Players::one(&far),
                world_seed: 1,
                rand: &mut rand,
            })
            .unwrap();
        }

        assert_eq!(before, w.mob_spawner_at(pos).unwrap().delay);
        assert_eq!(0, entities.mobs.len());
        assert_eq!(0, entities.particles.len());
        entities.deinit(gpa);
    }

    #[test]
    fn a_watched_spawner_counts_down_and_then_fills_the_room_with_mobs() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(11);

        let near = watcher_at(8.5, 8.5);
        {
            let mut context = test_context(gpa, &mut entities, &mut w, &near, &mut rand);

            let mut ticks: usize = 0;
            while ticks < 4000 && context.entities.mobs.is_empty() {
                tick_all(&mut context).unwrap();
                ticks += 1;
            }
        }

        assert!(!entities.mobs.is_empty());
        assert_eq!(mob::ZOMBIE, entities.mobs[0].type_id);
        assert!(
            w.mob_spawner_at(BlockPos::new(8, 1, 8)).unwrap().delay
                >= mob_spawner::DELAY_FLOOR
        );
        entities.deinit(gpa);
    }

    #[test]
    fn a_spawner_stops_once_its_own_mobs_crowd_around_it() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(11);

        let near = watcher_at(8.5, 8.5);
        {
            let mut context = test_context(gpa, &mut entities, &mut w, &near, &mut rand);
            for _ in 0..40000 {
                tick_all(&mut context).unwrap();
            }
        }

        assert_eq!(
            CROWD_LIMIT,
            entities.count_of_in_box(mob::ZOMBIE, crowd_box(BlockPos::new(8, 1, 8)))
        );
        entities.deinit(gpa);
    }

    #[test]
    fn a_spawner_naming_a_mob_nothing_answers_to_never_fires() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Rosebug").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(5);

        let near = watcher_at(8.5, 8.5);
        for _ in 0..4000 {
            tick_all(&mut Context {
                gpa,
                entities: &mut entities,
                world_map: &mut w,
                players: Players::one(&near),
                world_seed: 1,
                rand: &mut rand,
            })
            .unwrap();
        }

        assert_eq!(0, entities.mobs.len());
        assert_eq!(0, w.mob_spawner_at(BlockPos::new(8, 1, 8)).unwrap().delay);
        entities.deinit(gpa);
    }

    #[test]
    fn a_watched_spawner_smokes_and_flames_while_it_waits() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(3);

        let near = watcher_at(8.5, 8.5);
        tick_all(&mut Context {
            gpa,
            entities: &mut entities,
            world_map: &mut w,
            players: Players::one(&near),
            world_seed: 1,
            rand: &mut rand,
        })
        .unwrap();

        assert_eq!(2, entities.particles.len());
        entities.deinit(gpa);
    }

    #[test]
    fn a_watched_spawner_turns_and_turns_faster_the_closer_it_is_to_firing() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();

        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(3);

        let near = watcher_at(8.5, 8.5);
        let pos = BlockPos::new(8, 1, 8);
        let mut state = w.mob_spawner_at(pos).unwrap().clone();

        {
            let mut context = test_context(gpa, &mut entities, &mut w, &near, &mut rand);

            state.delay = 800;
            tick(&mut context, pos, &mut state).unwrap();
            let slow = state.yaw - state.prev_yaw;

            state.delay = 0;
            tick(&mut context, pos, &mut state).unwrap();
            let fast = state.yaw - state.prev_yaw;

            assert!(fast > slow);
        }
        entities.deinit(gpa);
    }

    #[test]
    fn breaking_the_spawner_block_forgets_the_spawner_behind_it() {
        let gpa = GPA;
        let mut w = spawner_world(gpa, "Zombie").unwrap();
        let pos = BlockPos::new(8, 1, 8);

        assert!(w.mob_spawner_at(pos).is_some());

        w.set_block_with_notify(pos, Block::air);
        w.forget_orphan_spawners();

        assert!(w.mob_spawner_at(pos).is_none());
    }
}
