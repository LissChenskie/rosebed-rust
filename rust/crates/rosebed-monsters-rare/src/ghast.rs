//! Port of `src/game/entity/Ghast.zig`.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;

use crate::shim::animal::{self, Animal, Players};
use crate::shim::assets;
use crate::shim::gpa::Gpa;
use crate::shim::mob::{self, Tick};
use crate::shim::physics;
use crate::shim::raycast;
use crate::shim::world::{self, Difficulty, JavaRandom, World};
use crate::shim::AnyResult;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut Ghast {
    unsafe { &mut *animal.cast::<Ghast>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a Ghast {
    unsafe { &*animal.cast::<Ghast>() }
}

#[repr(C)]
pub struct Ghast {
    pub animal: Animal,
    pub ticks_existed: i32,
    pub course_change_cooldown: i32,
    pub waypoint: Vec3,
    pub targeted_player: Option<animal::EntityId>,
    pub aggro_cooldown: i32,
    pub attack_counter: i32,
    pub prev_attack_counter: i32,
    pub pending_shot: Option<Shot>,
    pub pending_drops: u8,
}

pub const width: f64 = 4.0;
pub const height: f64 = 4.0;
pub const max_spawned_in_chunk: u32 = 1;
pub const spawn_roll: i32 = 20;

pub const waypoint_reach: f64 = 16.0;
pub const waypoint_min: f64 = 1.0;
pub const waypoint_max: f64 = 60.0;
pub const course_speed: f64 = 0.1;
pub const sight_range: f64 = 100.0;
pub const attack_range: f64 = 64.0;
pub const aggro_ticks: i32 = 20;
pub const charge_at: i32 = 10;
pub const fire_at: i32 = 20;
pub const reload_at: i32 = -40;
pub const muzzle_reach: f64 = 4.0;
pub const muzzle_lift: f64 = 0.5;
pub const player_eye_height: f64 = 0.12;

pub fn spec() -> animal::Spec {
    animal::Spec {
        width,
        height,
        movement: animal::Movement::Flying,
        immune_to_fire: true,
        takes_fall_damage: false,
        living_sound: Some(assets::sounds::mob::ghast::moan),
        hurt_sound: Some(assets::sounds::mob::ghast::scream),
        death_sound: Some(assets::sounds::mob::ghast::death),
        sound_volume: 10.0,
        ..animal::Spec::default()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub from: Vec3,
    pub toward: Vec3,
}

fn init(position: Vec3) -> Ghast {
    let mut ghast = Ghast {
        animal: animal::spawn(position, spec()),
        ticks_existed: 0,
        course_change_cooldown: 0,
        waypoint: Vec3::new(0.0, 0.0, 0.0),
        targeted_player: None,
        aggro_cooldown: 0,
        attack_counter: 0,
        prev_attack_counter: 0,
        pending_shot: None,
        pending_drops: 0,
    };
    ghast.animal.on_death = drop_few_items;
    ghast.animal.action_state = update_action_state;
    ghast
}

pub fn spawn(position: Vec3) -> Ghast {
    init(position)
}

impl Ghast {
    pub fn spawn(position: Vec3) -> Ghast {
        init(position)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit();
    }

    pub fn is_attacking(&self) -> bool {
        self.attack_counter > charge_at
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn render_attack_counter(&self, partial_ticks: f32) -> f32 {
        let prev = self.prev_attack_counter as f32;
        let now = self.attack_counter as f32;
        prev + (now - prev) * partial_ticks
    }

    pub fn take_shot(&mut self) -> Option<Shot> {
        let shot = self.pending_shot?;
        self.pending_shot = None;
        Some(shot)
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.ticks_existed += 1;
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    fn face(&mut self, yaw: f32) {
        self.animal.yaw = yaw;
        self.animal.render_yaw = yaw;
    }

    fn is_course_traversable(&self, world_map: &World, range: f64) -> bool {
        let position = self.animal.base.position;
        let step_x = (self.waypoint.x - position.x) / range;
        let step_y = (self.waypoint.y - position.y) / range;
        let step_z = (self.waypoint.z - position.z) / range;

        let mut bbox = self.animal.base.bounding_box();
        let mut step: i32 = 1;
        while (step as f64) < range {
            bbox = bbox.offset(step_x, step_y, step_z);
            if physics::is_box_obstructed(world_map, bbox) {
                return false;
            }
            step += 1;
        }
        true
    }

    fn can_see(&self, world_map: &World, view: animal::PlayerView) -> bool {
        let eye = Vec3::new(
            self.animal.base.position.x,
            self.animal.base.position.y + self.animal.eye_height(),
            self.animal.base.position.z,
        );
        let sight = Vec3::new(
            view.position.x - eye.x,
            view.position.y + player_eye_height - eye.y,
            view.position.z - eye.z,
        );
        let reach = sight.length_squared().sqrt();
        if reach == 0.0 {
            return true;
        }

        let along = Vec3::new(sight.x / reach, sight.y / reach, sight.z / reach);
        raycast::cast_blocks(world_map, eye, along, reach).is_none()
    }

    pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        if rand.next_int_bound(spawn_roll) != 0 {
            return false;
        }

        let bbox = self.animal.base.bounding_box();
        !physics::is_box_obstructed(world_map, bbox)
            && !physics::is_any_liquid(world_map, bbox)
            && world_map.difficulty.at_least(Difficulty::Easy)
    }

    pub fn to_record(&self) -> world::entity_nbt::Ghast {
        world::entity_nbt::Ghast { living: self.animal.to_record() }
    }

    pub fn from_record(record: world::entity_nbt::Ghast) -> Ghast {
        let mut ghast = init(record.living.position);
        ghast.animal.restore(record.living);
        ghast
    }
}

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Ghast>()) };
    let position = animal.base.position;

    animal.despawn_check(players, rand);
    self_.prev_attack_counter = self_.attack_counter;

    let to_waypoint = self_.waypoint.sub(position);
    let range = to_waypoint.length();

    if range < waypoint_min || range > waypoint_max {
        self_.waypoint = Vec3::new(
            position.x + (rand.next_float() as f64 * 2.0 - 1.0) * waypoint_reach,
            position.y + (rand.next_float() as f64 * 2.0 - 1.0) * waypoint_reach,
            position.z + (rand.next_float() as f64 * 2.0 - 1.0) * waypoint_reach,
        );
    }

    let course_was_due = self_.course_change_cooldown <= 0;
    self_.course_change_cooldown -= 1;
    if course_was_due {
        self_.course_change_cooldown += rand.next_int_bound(5) + 2;
        if self_.is_course_traversable(world_map, range) {
            animal.base.motion.x += to_waypoint.x / range * course_speed;
            animal.base.motion.y += to_waypoint.y / range * course_speed;
            animal.base.motion.z += to_waypoint.z / range * course_speed;
        } else {
            self_.waypoint = position;
        }
    }

    let mut target = match self_.targeted_player {
        Some(id) => players.by_id(id),
        None => None,
    };
    if let Some(view) = target {
        if !view.alive {
            self_.targeted_player = None;
            target = None;
        }
    }

    let mut reacquire = target.is_none();
    if !reacquire {
        reacquire = self_.aggro_cooldown <= 0;
        self_.aggro_cooldown -= 1;
    }
    if reacquire {
        target = players.closest_to(position, sight_range);
        self_.targeted_player = target.map(|view| view.id);
        if target.is_some() {
            self_.aggro_cooldown = aggro_ticks;
        }
    }

    let in_range = match target {
        Some(view) => animal.distance_squared_to(view.position) < attack_range * attack_range,
        None => false,
    };

    if !in_range {
        self_.face(heading_yaw(animal.base.motion.x, animal.base.motion.z));
        if self_.attack_counter > 0 {
            self_.attack_counter -= 1;
        }
        return;
    }

    let view = target.unwrap();
    let aim = Vec3::new(
        view.position.x - position.x,
        view.position.y + view.height / 2.0 - (position.y + height / 2.0),
        view.position.z - position.z,
    );
    self_.face(heading_yaw(aim.x, aim.z));

    if !self_.can_see(world_map, view) {
        if self_.attack_counter > 0 {
            self_.attack_counter -= 1;
        }
        return;
    }

    if self_.attack_counter == charge_at {
        animal.play_sound(world_map, assets::sounds::mob::ghast::charge, rand);
    }

    self_.attack_counter += 1;
    if self_.attack_counter != fire_at {
        return;
    }

    animal.play_sound(world_map, assets::sounds::mob::ghast::fireball, rand);

    let look = look_vector(animal.yaw, animal.pitch);
    self_.pending_shot = Some(Shot {
        from: Vec3::new(
            position.x + look.x * muzzle_reach,
            position.y + height / 2.0 + muzzle_lift,
            position.z + look.z * muzzle_reach,
        ),
        toward: aim,
    });
    self_.attack_counter = reload_at;
}

fn heading_yaw(x: f64, z: f64) -> f32 {
    let float_pi: f64 = std::f32::consts::PI as f64;
    (-x.atan2(z) * 180.0 / float_pi) as f32
}

fn look_vector(yaw: f32, pitch: f32) -> Vec3 {
    let degrees: f32 = std::f32::consts::PI / 180.0;
    let cos_yaw = util::cos(-yaw * degrees - std::f32::consts::PI);
    let sin_yaw = util::sin(-yaw * degrees - std::f32::consts::PI);
    let cos_pitch = -util::cos(-pitch * degrees);
    let sin_pitch = util::sin(-pitch * degrees);
    Vec3::new(
        (sin_yaw * cos_pitch) as f64,
        sin_pitch as f64,
        (cos_yaw * cos_pitch) as f64,
    )
}

fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Ghast>()) };
    self_.pending_drops = rand.next_int_bound(3) as u8;
}

#[derive(Clone, Copy)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Item(world::Item::gunpowder),
            count: 1,
            meta: 0,
        }
    }
}

impl Ghast {
    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops == 0 {
            return None;
        }
        let drops = Drops { count: self.pending_drops };
        self.pending_drops = 0;
        Some(drops)
    }
}

pub const wire_id: u8 = 56;
pub const watched_attacking: u8 = 16;

pub static mob_type: mob::Type = mob::Type {
    name: "Ghast",
    wire_id: Some(wire_id),
    vanishes_on_peaceful: true,
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    can_spawn_here: mob_can_spawn_here,
    after_tick: mob_after_tick,
    watch: mob_watch,
    adopt: mob_adopt,
    ..mob::DEFAULT_TYPE
};

fn mob_after_tick(animal: *mut Animal, tick_context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);
    let Some(shot) = self_.take_shot() else { return Ok(()) };

    let entities = unsafe { &mut *tick_context.entities };
    entities.shoot_fireball(tick_context.gpa, self_.animal.base.id, shot, tick_context.rand)
}

pub(crate) fn mob_watch(animal: *const Animal, out: &mut mob::Watched) {
    let self_ = parent_const(animal);
    out.add(
        watched_attacking,
        mob::MetadataValue::Byte(self_.is_attacking() as i8),
    );
}

pub(crate) fn mob_adopt(animal: *mut Animal, metadata: &mob::Metadata) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Ghast>()) };
    let Some(attacking) = metadata.byte_at(watched_attacking) else { return };
    self_.attack_counter = if attacking != 0 { charge_at + 1 } else { 0 };
    self_.prev_attack_counter = self_.attack_counter;
}

fn mob_spawn(gpa: Gpa, position: Vec3, _rand: &mut JavaRandom) -> AnyResult<*mut Animal> {
    let self_ = gpa.create(spawn(position));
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
    Ok(world::entity_nbt::store_ghast(&parent_const(animal).to_record()))
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_ghast(entity) else { return Ok(None) };
    let self_ = gpa.create(Ghast::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_can_spawn_here(
    animal: *const Animal,
    world_map: &World,
    _world_seed: i64,
    rand: &mut JavaRandom,
) -> bool {
    parent_const(animal).can_spawn_here(world_map, rand)
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<Ghast>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

impl crate::shim::entities::MobView for Ghast {
    const TYPE_ID: mob::Id = mob::ghast;
}
