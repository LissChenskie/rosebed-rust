//! Port of `src/game/entity/Chicken.zig`.

use rosebed_animal::animal::{self, Animal, Players, Spec};
use rosebed_core::math::{Vec3, util};

use crate::shims::Error;
use crate::shims::assets;
use crate::shims::mob;
use crate::shims::world::{self, JavaRandom, World};

pub const WIDTH: f64 = 0.3;
pub const HEIGHT: f64 = 0.4;
pub const MAX_HEALTH: i32 = 4;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    step_height: animal::DEFAULT_STEP_HEIGHT,
    movement: animal::Movement::Walking,
    immune_to_fire: false,
    breathes_underwater: false,
    takes_fall_damage: false,
    move_speed: animal::DEFAULT_MOVE_SPEED,
    eye_fraction: animal::EYE_HEIGHT_FRACTION,
    living_sound: Some(assets::sounds::mob::CHICKEN),
    living_sound_of: None,
    hurt_sound: Some(assets::sounds::mob::CHICKEN_HURT),
    death_sound: Some(assets::sounds::mob::CHICKEN_HURT),
    sound_volume: animal::DEFAULT_SOUND_VOLUME,
    talk_interval: animal::PASSIVE_TALK_INTERVAL,
};

pub const EGG_INTERVAL: i32 = 6000;

const WING_BEAT: f32 = 2.0;
const WING_SLOWDOWN: f32 = 0.9;
const REACH_STEP: f32 = 0.3;
const FLUTTER_DRAG: f64 = 0.6;

/// `Chicken` embeds its `Animal` as the first field; the original recovers the
/// chicken from an `*Animal` with `@fieldParentPtr("animal", animal)`, which
/// Rust mirrors by casting between the two pointers (`#[repr(C)]` guarantees
/// the first field sits at offset zero).
#[repr(C)]
pub struct Chicken {
    pub animal: Animal,
    pub wing_rotation: f32,
    pub prev_wing_rotation: f32,
    pub wing_reach: f32,
    pub prev_wing_reach: f32,
    pub wing_speed: f32,
    pub egg_timer: Option<i32>,
    pub pending_eggs: u8,
    pub pending_feathers: u8,
}

impl Chicken {
    fn init(position: Vec3) -> Chicken {
        let mut chicken = Chicken {
            animal: animal::spawn(position, SPEC),
            wing_rotation: 0.0,
            prev_wing_rotation: 0.0,
            wing_reach: 0.0,
            prev_wing_reach: 0.0,
            wing_speed: 1.0,
            egg_timer: None,
            pending_eggs: 0,
            pending_feathers: 0,
        };
        chicken.animal.on_death = Self::drop_few_items;
        chicken
    }

    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Chicken {
        let mut chicken = Self::init(position);
        chicken.egg_timer = Some(Self::next_egg_timer(rand));
        chicken
    }

    pub fn deinit(&mut self) {
        self.animal.deinit();
    }

    fn next_egg_timer(rand: &mut JavaRandom) -> i32 {
        rand.next_int_bound(EGG_INTERVAL) + EGG_INTERVAL
    }

    fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
        // Mirrors `@fieldParentPtr("animal", animal)`.
        let self_ptr = animal as *mut Animal as *mut Chicken;
        let feathers = rand.next_int_bound(3) as u8;
        // SAFETY: `animal` is the first field of a live `Chicken`.
        unsafe {
            (*self_ptr).pending_feathers = feathers;
        }
    }

    pub fn tick(
        &mut self,
        world_map: &World,
        players: Players,
        rand: &mut JavaRandom,
    ) -> Result<(), Error> {
        self.animal.tick(world_map, players, rand);

        let on_ground = self.animal.base.on_ground;

        self.prev_wing_rotation = self.wing_rotation;
        self.prev_wing_reach = self.wing_reach;
        self.wing_reach += if on_ground {
            -REACH_STEP
        } else {
            4.0 * REACH_STEP
        };
        self.wing_reach = self.wing_reach.clamp(0.0, 1.0);

        if !on_ground && self.wing_speed < 1.0 {
            self.wing_speed = 1.0;
        }
        self.wing_speed *= WING_SLOWDOWN;

        if !on_ground && self.animal.base.motion.y < 0.0 {
            self.animal.base.motion.y *= FLUTTER_DRAG;
        }
        self.wing_rotation += self.wing_speed * WING_BEAT;

        if self.animal.base.remote.is_some() {
            return Ok(());
        }

        let timer = self.egg_timer.unwrap_or_else(|| Self::next_egg_timer(rand)) - 1;
        if timer <= 0 {
            self.animal
                .play_sound(world_map, assets::sounds::mob::CHICKEN_PLOP, rand);
            self.pending_eggs += 1;
            self.egg_timer = Some(Self::next_egg_timer(rand));
        } else {
            self.egg_timer = Some(timer);
        }
        Ok(())
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_eggs > 0 {
            let drops = Drops {
                count: self.pending_eggs,
                id: world::Item::egg,
            };
            self.pending_eggs = 0;
            return Some(drops);
        }
        if self.pending_feathers > 0 {
            let drops = Drops {
                count: self.pending_feathers,
                id: world::Item::feather,
            };
            self.pending_feathers = 0;
            return Some(drops);
        }
        None
    }

    pub fn wing_flap(&self, partial_ticks: f32) -> f32 {
        let rotation = self.prev_wing_rotation
            + (self.wing_rotation - self.prev_wing_rotation) * partial_ticks;
        let reach = self.prev_wing_reach + (self.wing_reach - self.prev_wing_reach) * partial_ticks;
        (util::sin(rotation) + 1.0) * reach
    }

    pub fn to_record(&self) -> world::entity_nbt::Chicken {
        world::entity_nbt::Chicken {
            living: self.animal.to_record(),
        }
    }

    pub fn from_record(record: world::entity_nbt::Chicken) -> Chicken {
        let mut chicken = Self::init(record.living.position);
        chicken.animal.restore(record.living);
        chicken
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub id: world::Item,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(self.id),
            count: 1,
            meta: 0,
        }
    }
}

pub const WIRE_ID: u8 = 93;

pub const MOB_TYPE: mob::Type = mob::Type {
    name: "Chicken",
    wire_id: Some(WIRE_ID),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    watch: mob::watch_nothing,
    adopt: mob::adopt_nothing,
};

fn mob_spawn(position: Vec3, rand: &mut JavaRandom) -> Result<*mut Animal, Error> {
    let mut chicken = Box::new(Chicken::spawn(position, rand));
    let animal: *mut Animal = &mut chicken.animal;
    std::mem::forget(chicken);
    Ok(animal)
}

fn mob_tick(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) -> Result<(), Error> {
    let self_ptr = animal as *mut Animal as *mut Chicken;
    // SAFETY: `animal` is the first field of a live `Chicken`.
    unsafe { (*self_ptr).tick(world_map, players, rand) }
}

fn mob_take_drops(animal: &mut Animal) -> Option<mob::Drops> {
    let self_ptr = animal as *mut Animal as *mut Chicken;
    // SAFETY: `animal` is the first field of a live `Chicken`.
    let drops = unsafe { (*self_ptr).take_drops() }?;
    Some(mob::Drops {
        count: drops.count,
        stack: drops.stack(),
    })
}

fn mob_store(animal: &mut Animal) -> Result<world::nbt::Tag, Error> {
    let self_ptr = animal as *mut Animal as *mut Chicken;
    // SAFETY: `animal` is the first field of a live `Chicken`.
    let record = unsafe { (*self_ptr).to_record() };
    Ok(world::entity_nbt::store_chicken(&record))
}

fn mob_load(entity: world::nbt::Compound) -> Result<Option<*mut Animal>, Error> {
    let Some(record) = world::entity_nbt::load_chicken(&entity) else {
        return Ok(None);
    };
    let mut chicken = Box::new(Chicken::from_record(record));
    let animal: *mut Animal = &mut chicken.animal;
    std::mem::forget(chicken);
    Ok(Some(animal))
}

fn mob_destroy(animal: *mut Animal) {
    // SAFETY: `animal` came from `mob_spawn`/`mob_load`, which leaked a
    // `Box<Chicken>` whose first field is the animal.
    unsafe {
        drop(Box::from_raw(animal as *mut Chicken));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::world::testing;
    use crate::shims::world::Block;

    #[test]
    fn a_dying_chicken_drops_nought_to_two_feathers() {
        let w = World::init();
        let mut dropped_nothing = false;
        let mut dropped_something = false;

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed as i64);
            let mut chicken = Chicken::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

            chicken.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
            assert!(!chicken.animal.is_alive());

            if let Some(drops) = chicken.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(world::Item::feather, drops.id);
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }

            assert!(chicken.take_drops().is_none());
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
    }

    fn grass_field(radius: i32) -> World {
        let mut w = World::init();
        for chunk_x in -radius..=radius {
            for chunk_z in -radius..=radius {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..rosebed_chunk::chunk::WIDTH {
                    for z in 0..rosebed_chunk::chunk::WIDTH {
                        chunk.set_block(x as u32, 0, z as u32, Block::grass);
                        chunk.set_sky_light(x as u32, 1, z as u32, 15);
                    }
                }
            }
        }
        w
    }

    #[test]
    fn a_chicken_lays_one_egg_when_its_clutch_runs_out_then_begins_another() {
        let w = grass_field(4);

        let mut rand = JavaRandom::new(4);
        let mut chicken = Chicken::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        chicken.egg_timer = Some(1);

        chicken.tick(&w, Players::default(), &mut rand).unwrap();

        let drops = chicken.take_drops().unwrap();
        assert_eq!(world::Item::egg, drops.id);
        assert_eq!(1u8, drops.count);
        assert_eq!(world::Id::Item(world::Item::egg), drops.stack().id);
        assert!(chicken.take_drops().is_none());

        assert!(chicken.egg_timer.unwrap() >= EGG_INTERVAL);
        assert!(chicken.egg_timer.unwrap() <= EGG_INTERVAL * 2);

        chicken.tick(&w, Players::default(), &mut rand).unwrap();
        assert!(chicken.take_drops().is_none());
    }

    #[test]
    fn a_chicken_has_nothing_to_lay_before_its_timer_runs_out() {
        let w = grass_field(4);

        let mut rand = JavaRandom::new(1);
        let mut chicken = Chicken::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);

        for _ in 0..EGG_INTERVAL - 1 {
            chicken.tick(&w, Players::default(), &mut rand).unwrap();
            assert!(chicken.animal.is_alive());
            assert!(chicken.take_drops().is_none());
        }
    }

    #[test]
    #[ignore = "needs Animal movement/fall physics and World collision, which are not ported yet"]
    fn a_chicken_flutters_down_instead_of_falling_and_lands_unhurt() {
        let w = testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut chicken = Chicken::spawn(Vec3::new(8.5, 40.0, 8.5), &mut rand);

        let mut fastest: f64 = 0.0;
        for _ in 0..600 {
            chicken.tick(&w, Players::default(), &mut rand).unwrap();
            fastest = fastest.min(chicken.animal.base.motion.y);
            if chicken.animal.base.on_ground {
                break;
            }
        }

        assert!(chicken.animal.base.on_ground);
        assert_eq!(MAX_HEALTH, chicken.animal.health);

        assert!(fastest > -0.5);
    }

    #[test]
    #[ignore = "needs Animal movement/fall physics and World collision, which are not ported yet"]
    fn the_wings_beat_while_the_chicken_is_in_the_air_and_settle_once_it_lands() {
        let w = testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut chicken = Chicken::spawn(Vec3::new(8.5, 20.0, 8.5), &mut rand);

        for _ in 0..40 {
            chicken.tick(&w, Players::default(), &mut rand).unwrap();
        }
        assert!((chicken.wing_reach - 1.0).abs() < 1.0e-6);
        assert!(chicken.wing_flap(1.0) >= 0.0);

        for _ in 0..600 {
            chicken.tick(&w, Players::default(), &mut rand).unwrap();
            if chicken.animal.base.on_ground && chicken.wing_reach == 0.0 {
                break;
            }
        }

        assert!(chicken.animal.base.on_ground);
        assert!((chicken.wing_reach - 0.0).abs() < 1.0e-6);
        assert!((chicken.wing_flap(1.0) - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_chicken_keeps_its_wounds_across_a_record_round_trip_and_starts_a_fresh_clutch() {
        let w = testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut chicken = Chicken::spawn(Vec3::new(12.5, 64.0, -3.25), &mut rand);
        chicken.animal.health = 2;
        chicken.animal.yaw = 42.0;
        chicken.egg_timer = Some(3);

        let mut restored = Chicken::from_record(chicken.to_record());

        assert_eq!(2, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert!((restored.animal.base.position.x - 12.5).abs() < 1.0e-9);

        // The clutch it was part way through is not in the save, so its first
        // tick starts another.
        assert!(restored.egg_timer.is_none());
        restored.tick(&w, Players::default(), &mut rand).unwrap();
        assert!(restored.egg_timer.unwrap() >= EGG_INTERVAL - 1);
        assert!(restored.take_drops().is_none());
    }
}
