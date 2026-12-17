//! Port of `src/game/entity/Squid.zig`.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;

use crate::shim::animal::{self, Animal, Players};
use crate::shim::gpa::Gpa;
use crate::shim::mob;
use crate::shim::physics;
use crate::shim::world::{self, JavaRandom, World};
use crate::shim::AnyResult;

const float_pi: f32 = std::f32::consts::PI;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut Squid {
    unsafe { &mut *animal.cast::<Squid>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a Squid {
    unsafe { &*animal.cast::<Squid>() }
}

#[repr(C)]
pub struct Squid {
    pub animal: Animal,
    pub tilt: f32,
    pub prev_tilt: f32,
    pub spin: f32,
    pub prev_spin: f32,
    pub wave: f32,
    pub prev_wave: f32,
    pub tentacle_angle: f32,
    pub prev_tentacle_angle: f32,
    pub motion_speed: f32,
    pub wave_speed: f32,
    pub flap: f32,
    pub drift: [f32; 3],
    pub pending_ink: u8,
}

pub const width: f64 = 0.95;
pub const height: f64 = 0.95;

pub const water_reach: f64 = -0.6;

const stroke_span: f32 = 0.75;
const stroke_decay: f32 = 0.8;
const glide_decay: f32 = 0.9;
const flap_decay: f32 = 0.99;
const tentacle_reach: f32 = float_pi * 0.25;
const turn_rate: f32 = 0.1;
const beached_pitch: f32 = -90.0;
const beached_turn: f64 = 0.02;
const beached_gravity: f64 = 0.08;
const beached_drag: f64 = 0.98;
const drift_reach: f32 = 0.2;
const drift_lift: f32 = 0.2;
const drift_sink: f32 = -0.1;
const course_roll: i32 = 50;
const wave_reroll: i32 = 10;

pub fn spec() -> animal::Spec {
    animal::Spec {
        width,
        height,
        movement: animal::Movement::Drifting,
        breathes_underwater: true,
        hurt_sound: None,
        death_sound: None,
        sound_volume: 0.4,
        talk_interval: animal::passive_talk_interval,
        ..animal::Spec::default()
    }
}

fn init(position: Vec3) -> Squid {
    let mut squid = Squid {
        animal: animal::spawn(position, spec()),
        tilt: 0.0,
        prev_tilt: 0.0,
        spin: 0.0,
        prev_spin: 0.0,
        wave: 0.0,
        prev_wave: 0.0,
        tentacle_angle: 0.0,
        prev_tentacle_angle: 0.0,
        motion_speed: 0.0,
        wave_speed: 0.0,
        flap: 0.0,
        drift: [0.0, 0.0, 0.0],
        pending_ink: 0,
    };
    squid.animal.on_death = drop_few_items;
    squid.animal.action_state = update_action_state;
    squid.animal.after_move = swim;
    squid
}

pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Squid {
    let mut squid = init(position);
    squid.wave_speed = next_wave_speed(rand);
    squid
}

impl Squid {
    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Squid {
        crate::squid::spawn(position, rand)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    pub fn is_in_water(&mut self, world_map: &World) -> bool {
        let bbox = self.animal.base.bounding_box().expand(0.0, water_reach, 0.0);
        let Some(push) = physics::handle_water_movement(world_map, bbox) else {
            return false;
        };
        self.animal.base.motion = self.animal.base.motion.add(push);
        true
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        !physics::is_box_obstructed(world_map, self.animal.base.bounding_box())
    }

    pub fn render_tilt(&self, partial_ticks: f32) -> f32 {
        self.prev_tilt + (self.tilt - self.prev_tilt) * partial_ticks
    }

    pub fn render_spin(&self, partial_ticks: f32) -> f32 {
        self.prev_spin + (self.spin - self.prev_spin) * partial_ticks
    }

    pub fn render_tentacle_angle(&self, partial_ticks: f32) -> f32 {
        self.prev_tentacle_angle
            + (self.tentacle_angle - self.prev_tentacle_angle) * partial_ticks
    }

    pub fn to_record(&self) -> world::entity_nbt::Squid {
        world::entity_nbt::Squid { living: self.animal.to_record() }
    }

    pub fn from_record(record: world::entity_nbt::Squid) -> Squid {
        let mut squid = init(record.living.position);
        squid.animal.restore(record.living);
        squid
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_ink == 0 {
            return None;
        }
        let drops = Drops { count: self.pending_ink };
        self.pending_ink = 0;
        Some(drops)
    }
}

fn next_wave_speed(rand: &mut JavaRandom) -> f32 {
    1.0 / (rand.next_float() + 1.0) * 0.2
}

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Squid>()) };

    let adrift = self_.drift[0] == 0.0 && self_.drift[1] == 0.0 && self_.drift[2] == 0.0;
    if rand.next_int_bound(course_roll) == 0 || !animal.base.in_water || adrift {
        let heading = rand.next_float() * float_pi * 2.0;
        self_.drift = [
            util::cos(heading) * drift_reach,
            drift_sink + rand.next_float() * drift_lift,
            util::sin(heading) * drift_reach,
        ];
    }

    animal.despawn_check(players, rand);

    // Vanilla tests the water once more before it moves, and that test is what pushes
    // a squid along a current: the swim step below overwrites the motion it reads.
    let _ = self_.is_in_water(world_map);
}

fn swim(animal: &mut Animal, world_map: &World, rand: &mut JavaRandom) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Squid>()) };

    self_.prev_tilt = self_.tilt;
    self_.prev_spin = self_.spin;
    self_.prev_wave = self_.wave;
    self_.prev_tentacle_angle = self_.tentacle_angle;

    self_.wave += self_.wave_speed;
    if self_.wave > float_pi * 2.0 {
        self_.wave -= float_pi * 2.0;
        if rand.next_int_bound(wave_reroll) == 0 {
            self_.wave_speed = next_wave_speed(rand);
        }
    }

    if !self_.is_in_water(world_map) {
        self_.tentacle_angle = util::sin(self_.wave).abs() * tentacle_reach;
        animal.base.motion.x = 0.0;
        animal.base.motion.y -= beached_gravity;
        animal.base.motion.y *= beached_drag;
        animal.base.motion.z = 0.0;
        self_.tilt = (self_.tilt as f64 + (beached_pitch - self_.tilt) as f64 * beached_turn) as f32;
        return;
    }

    if self_.wave < float_pi {
        let stroke = self_.wave / float_pi;
        self_.tentacle_angle = util::sin(stroke * stroke * float_pi) * tentacle_reach;
        if stroke > stroke_span {
            self_.motion_speed = 1.0;
            self_.flap = 1.0;
        } else {
            self_.flap *= stroke_decay;
        }
    } else {
        self_.tentacle_angle = 0.0;
        self_.motion_speed *= glide_decay;
        self_.flap *= flap_decay;
    }

    animal.base.motion = Vec3::new(
        (self_.drift[0] * self_.motion_speed) as f64,
        (self_.drift[1] * self_.motion_speed) as f64,
        (self_.drift[2] * self_.motion_speed) as f64,
    );

    let flat = util::sqrt_f(
        animal.base.motion.x * animal.base.motion.x
            + animal.base.motion.z * animal.base.motion.z,
    );
    animal.render_yaw +=
        (heading_degrees(animal.base.motion.x, animal.base.motion.z) - animal.render_yaw)
            * turn_rate;
    animal.yaw = animal.render_yaw;
    self_.spin += float_pi * self_.flap * 1.5;
    self_.tilt += (heading_degrees(flat as f64, animal.base.motion.y) - self_.tilt) * turn_rate;
}

fn heading_degrees(x: f64, z: f64) -> f32 {
    -(x.atan2(z) as f32) * 180.0 / float_pi
}

fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Squid>()) };
    self_.pending_ink = (rand.next_int_bound(3) + 1) as u8;
}

#[derive(Clone, Copy)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(world::Item::dye),
            count: 1,
            meta: world::item::dye_meta_ink,
        }
    }
}

pub const wire_id: u8 = 94;

pub static mob_type: mob::Type = mob::Type {
    name: "Squid",
    wire_id: Some(wire_id),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    can_spawn_here: mob_can_spawn_here,
    ..mob::DEFAULT_TYPE
};

fn mob_spawn(gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> AnyResult<*mut Animal> {
    let self_ = gpa.create(spawn(position, rand));
    Ok(unsafe { &mut (*self_).animal })
}

fn mob_tick(
    animal: *mut Animal,
    gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    parent(animal).tick(gpa, world_map, players, rand)
}

fn mob_take_drops(animal: *mut Animal) -> Option<mob::Drops> {
    let self_ = parent(animal);
    let drops = self_.take_drops()?;
    Some(mob::Drops { count: drops.count, stack: drops.stack() })
}

fn mob_store(animal: *mut Animal, gpa: Gpa) -> AnyResult<world::nbt::Tag> {
    Ok(world::entity_nbt::store_squid(&parent_const(animal).to_record()))
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_squid(entity) else { return Ok(None) };
    let self_ = gpa.create(Squid::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_can_spawn_here(
    animal: *const Animal,
    world_map: &World,
    _world_seed: i64,
    _rand: &mut JavaRandom,
) -> bool {
    parent_const(animal).can_spawn_here(world_map)
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<Squid>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

impl crate::shim::entities::MobView for Squid {
    const TYPE_ID: mob::Id = mob::squid;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::world::Block;

    fn sea_world(surface: u32) -> World {
        let mut w = World::new();

        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..rosebed_chunk::chunk::WIDTH as u32 {
                    for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                        chunk.set_block(x, 0, z, Block::stone);
                        for y in 1..=surface {
                            chunk.set_block(x, y, z, Block::stationary_water);
                        }
                    }
                }
            }
        }
        w
    }

    #[test]
    fn a_squid_never_runs_out_of_air_however_long_it_stays_under() {
        let gpa = Gpa::global;
        let mut w = sea_world(20);

        let mut rand = JavaRandom::new(3);
        let mut squid = Squid::spawn(Vec3::new(8.5, 10.0, 8.5), &mut rand);

        for _ in 0..400 {
            squid.tick(gpa, &w, Players::default(), &mut rand).unwrap();
        }

        assert_eq!(animal::max_air, squid.animal.air);
        assert_eq!(squid.animal.max_health, squid.animal.health);
    }

    #[test]
    fn the_wave_phase_drives_the_tentacles_and_only_a_stroke_pushes_the_squid_along() {
        let gpa = Gpa::global;
        let mut w = sea_world(20);

        let mut rand = JavaRandom::new(5);
        let mut squid = Squid::spawn(Vec3::new(8.5, 10.0, 8.5), &mut rand);

        let mut widest: f32 = 0.0;
        let mut fastest: f64 = 0.0;
        for _ in 0..200 {
            squid.tick(gpa, &w, Players::default(), &mut rand).unwrap();
            widest = widest.max(squid.tentacle_angle);
            fastest = fastest.max(
                squid.animal.base.motion.x.abs() + squid.animal.base.motion.z.abs(),
            );
            assert!(squid.wave >= 0.0 && squid.wave <= float_pi * 2.0);
            assert!(squid.tentacle_angle <= tentacle_reach + 1.0e-6);
        }

        assert!(widest > 0.0);
        assert!(fastest > 0.0);
    }

    #[test]
    fn a_squid_out_of_water_stops_swimming_sinks_and_rolls_onto_its_side() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(7);
        let mut squid = Squid::spawn(Vec3::new(8.5, 20.0, 8.5), &mut rand);

        for _ in 0..40 {
            squid.tick(gpa, &w, Players::default(), &mut rand).unwrap();
            assert_eq!(0.0, squid.animal.base.motion.x);
            assert_eq!(0.0, squid.animal.base.motion.z);
        }

        assert!(squid.animal.base.position.y < 20.0);
        assert!(squid.tilt < 0.0 && squid.tilt > beached_pitch);
    }

    #[test]
    fn a_dying_squid_drops_one_to_three_ink_sacs() {
        let mut w = World::new();
        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut squid = Squid::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

            let _ = squid.animal.hurt(&w, squid.animal.max_health, None, &mut rand);
            assert!(!squid.animal.is_alive());

            let drops = squid.take_drops().unwrap();
            assert!(drops.count >= 1 && drops.count <= 3);
            assert_eq!(world::Id::Item(world::Item::dye), drops.stack().id);
            assert_eq!(world::item::dye_meta_ink, drops.stack().meta);
            assert!(squid.take_drops().is_none());
        }
        w.deinit();
    }

    #[test]
    fn a_squid_keeps_its_wounds_and_its_bearing_across_a_record_round_trip() {
        let gpa = Gpa::global;

        let mut rand = JavaRandom::new(0);
        let mut squid = Squid::spawn(Vec3::new(12.5, 64.0, -3.25), &mut rand);
        squid.animal.health = 4;
        squid.animal.yaw = 42.0;

        let tag = world::entity_nbt::store_squid(&squid.to_record());

        let compound = match &tag {
            world::nbt::Tag::Compound(compound) => compound,
            _ => panic!("expected a compound"),
        };
        let restored = Squid::from_record(world::entity_nbt::load_squid(compound).unwrap());
        assert_eq!(4, restored.animal.health);
        assert_eq!(42.0, restored.animal.yaw);
        assert_eq!(12.5, restored.animal.base.position.x);
        assert_eq!(-3.25, restored.animal.base.position.z);
        assert_eq!(animal::Movement::Drifting, restored.animal.movement);
    }
}
