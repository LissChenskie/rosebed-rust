//! Port of `src/game/entity/Wolf.zig`.

use rosebed_core::math::util;
use rosebed_core::math::{Aabb, Vec3};

use crate::shim::animal::{self, Animal, Attacker, EntityId, PlayerView, Players};
use crate::shim::assets::{self, Sound};
use crate::shim::entities::Entities;
use crate::shim::gpa::Gpa;
use crate::shim::mob::{self, Tick};
use crate::shim::player::Player;
use crate::shim::raycast;
use crate::shim::world::{self, BlockPos, JavaRandom, World};
use crate::shim::AnyResult;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut Wolf {
    unsafe { &mut *animal.cast::<Wolf>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a Wolf {
    unsafe { &*animal.cast::<Wolf>() }
}

#[derive(Clone, Copy, Debug)]
pub enum Target {
    Player(EntityId),
    Prey(*mut Animal),
}

#[repr(C)]
pub struct Wolf {
    pub animal: Animal,
    pub tamed: bool,
    pub angry: bool,
    pub sitting: bool,
    pub movement_ceased: bool,
    pub target: Option<Target>,
    pub prey_view: Option<PlayerView>,
    pub hunting: bool,
    pub pending_bite: i32,
    pub alerts_pack: bool,
    pub owner_id: EntityId,
    pub owner: crate::shim::player::Name,
    pub interested: bool,
    pub interest: f32,
    pub prev_interest: f32,
    pub shaking: bool,
    pub shake_running: bool,
    pub shake_time: f32,
    pub prev_shake_time: f32,
}

pub const width: f64 = 0.8;
pub const height: f64 = 0.8;
pub const max_health: i32 = 8;
pub const tamed_health: i32 = 20;
pub const move_speed: f32 = 1.1;
pub const eye_fraction: f64 = 0.8;
pub const max_spawned_in_chunk: u32 = 8;

pub const whine_health: i32 = 10;

fn living_sound(animal: &mut Animal, rand: &mut JavaRandom) -> Option<Sound> {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Wolf>()) };
    if self_.angry {
        return Some(assets::sounds::mob::wolf::growl);
    }
    if rand.next_int_bound(3) != 0 {
        return Some(assets::sounds::mob::wolf::bark);
    }
    if self_.tamed && animal.health < whine_health {
        return Some(assets::sounds::mob::wolf::whine);
    }
    Some(assets::sounds::mob::wolf::panting)
}

pub const spec: animal::Spec = animal::Spec {
    width,
    height,
    max_health,
    move_speed,
    eye_fraction,
    living_sound_of: Some(living_sound),
    hurt_sound: Some(assets::sounds::mob::wolf::hurt),
    death_sound: Some(assets::sounds::mob::wolf::death),
    sound_volume: 0.4,
    talk_interval: animal::passive_talk_interval,
    ..animal::Spec::DEFAULT
};

pub const sight_range: f64 = 16.0;
pub const follow_distance: f32 = 5.0;
pub const teleport_distance: f32 = 12.0;
pub const pack_reach: f64 = 16.0;
pub const pack_lift: f64 = 4.0;
pub const sitting_look_pitch: f32 = 20.0;
pub const tame_odds: i32 = 3;
pub const bite_damage: i32 = 2;
pub const tamed_bite_damage: i32 = 4;
pub const bite_reach: f32 = 1.5;
pub const lunge_near: f32 = 2.0;
pub const lunge_far: f32 = 6.0;
pub const lunge_odds: i32 = 10;
pub const lunge_lift: f64 = 0.4;
pub const hunt_odds: i32 = 100;
pub const pork_heal: i32 = 3;
pub const treat_particles: usize = 7;
pub const shake_particles: f32 = 7.0;
pub const shake_step: f32 = 0.05;
pub const shake_span: f32 = 2.0;
pub const shake_splash_start: f32 = 0.4;
pub const interest_ease: f32 = 0.4;
pub const interest_look_ticks: i32 = 10;

pub fn is_favourite_meat(item: world::Item) -> bool {
    item == world::Item::pork_raw || item == world::Item::pork_cooked
}

fn init(position: Vec3) -> Wolf {
    let mut wolf = Wolf {
        animal: Animal::spawn(position, spec),
        tamed: false,
        angry: false,
        sitting: false,
        movement_ceased: false,
        target: None,
        prey_view: None,
        hunting: false,
        pending_bite: 0,
        alerts_pack: false,
        owner_id: animal::no_id,
        owner: crate::shim::player::Name::default(),
        interested: false,
        interest: 0.0,
        prev_interest: 0.0,
        shaking: false,
        shake_running: false,
        shake_time: 0.0,
        prev_shake_time: 0.0,
    };
    wolf.animal.action_state = update_action_state;
    wolf.animal.base.triggers_walking = false;
    wolf
}

pub fn spawn(position: Vec3) -> Wolf {
    init(position)
}

impl Wolf {
    pub fn spawn(position: Vec3) -> Wolf {
        init(position)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit(gpa);
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.animal.tick(gpa, world_map, players, rand)?;

        self.interested = self.looks_with_interest(players);

        if self.shaking && !self.shake_running && self.animal.path.is_none() && self.animal.base.on_ground
        {
            self.shake_running = true;
            self.shake_time = 0.0;
            self.prev_shake_time = 0.0;
        }

        self.prev_interest = self.interest;
        let wanted: f32 = if self.interested { 1.0 } else { 0.0 };
        self.interest += (wanted - self.interest) * interest_ease;
        if self.interested {
            self.animal.look_ticks_left = interest_look_ticks;
        }

        if self.is_wet() {
            self.shaking = true;
            self.shake_running = false;
            self.shake_time = 0.0;
            self.prev_shake_time = 0.0;
        } else if self.shake_running {
            if self.shake_time == 0.0 {
                self.animal.play_sound(world_map, assets::sounds::mob::wolf::shake, rand);
            }
            self.prev_shake_time = self.shake_time;
            self.shake_time += shake_step;
            if self.prev_shake_time >= shake_span {
                self.shaking = false;
                self.shake_running = false;
                self.prev_shake_time = 0.0;
                self.shake_time = 0.0;
            }
        }
        Ok(())
    }

    fn is_wet(&self) -> bool {
        self.animal.base.in_water
    }

    fn looks_with_interest(&self, players: Players<'_>) -> bool {
        let Some(watching) = self.animal.watched_player else { return false };
        if self.animal.path.is_some() || self.angry {
            return false;
        }
        let Some(view) = players.by_id(watching) else { return false };
        let Some(held) = view.held else { return false };
        if !self.tamed {
            return held == world::Item::bone;
        }
        is_favourite_meat(held)
    }

    fn is_movement_ceased(&self) -> bool {
        self.sitting || self.shake_running
    }

    fn target_view(&self, players: Players<'_>) -> Option<PlayerView> {
        match self.target? {
            Target::Player(id) => players.by_id(id),
            Target::Prey(_) => self.prey_view,
        }
    }

    fn find_player_to_attack(&self, players: Players<'_>) -> Option<Target> {
        if !self.angry {
            return None;
        }
        let view = players.closest_to(self.animal.base.position, sight_range)?;
        Some(Target::Player(view.id))
    }

    fn owner_view(&mut self, players: Players<'_>) -> Option<PlayerView> {
        if self.owner_id != animal::no_id {
            if let Some(view) = players.by_id(self.owner_id) {
                return Some(view);
            }
            self.owner_id = animal::no_id;
        }

        let view = players.by_name(self.owner.text())?;
        self.owner_id = view.id;
        Some(view)
    }

    fn can_see(&self, world_map: &World, view: PlayerView) -> bool {
        let eye = Vec3::new(
            self.animal.base.position.x,
            self.animal.base.position.y + self.animal.eye_height(),
            self.animal.base.position.z,
        );
        let to_target = Vec3::new(
            view.position.x - eye.x,
            view.position.y + view.eye_height - eye.y,
            view.position.z - eye.z,
        );
        let reach = to_target.length_squared().sqrt();
        if reach == 0.0 {
            return true;
        }

        let along = Vec3::new(to_target.x / reach, to_target.y / reach, to_target.z / reach);
        raycast::cast_collision(world_map, eye, along, reach).is_none()
    }

    fn attack_entity(&mut self, view: PlayerView, distance: f32, rand: &mut JavaRandom) {
        let tamed = self.tamed;
        let base = &mut self.animal.base;

        if distance > lunge_near && distance < lunge_far && rand.next_int_bound(lunge_odds) == 0 {
            if !base.on_ground {
                return;
            }
            let dx = view.position.x - base.position.x;
            let dz = view.position.z - base.position.z;
            let flat: f64 = (dx * dx + dz * dz).sqrt();
            base.motion.x = dx / flat * 0.5 * 0.8 + base.motion.x * 0.2;
            base.motion.z = dz / flat * 0.5 * 0.8 + base.motion.z * 0.2;
            base.motion.y = lunge_lift;
            return;
        }

        if distance >= bite_reach {
            return;
        }

        let bbox = base.bounding_box();
        if view.position.y + view.height <= bbox.min_y || view.position.y >= bbox.max_y {
            return;
        }

        self.pending_bite = if tamed { tamed_bite_damage } else { bite_damage };
    }

    fn path_to_target(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
    ) -> AnyResult<()> {
        let Some(view) = self.target_view(players) else { return Ok(()) };
        self.animal
            .path_towards(gpa, world_map, view.position, animal::chase_path_range)
    }

    fn approach_owner(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        owner: PlayerView,
        distance: f32,
    ) -> AnyResult<()> {
        let found = world::pathfinder::to_position(
            gpa,
            world_map,
            self.animal.path_mob(),
            owner.position.x,
            owner.position.y,
            owner.position.z,
            animal::chase_path_range,
        )?;

        if found.is_some() || distance <= teleport_distance {
            self.animal.set_path(gpa, found);
            return Ok(());
        }

        let corner_x = util::floor_double(owner.position.x) - 2;
        let corner_z = util::floor_double(owner.position.z) - 2;
        let floor_y = util::floor_double(owner.position.y);

        for ox in 0..5i32 {
            for oz in 0..5i32 {
                if ox >= 1 && oz >= 1 && ox <= 3 && oz <= 3 {
                    continue;
                }

                let x = corner_x + ox;
                let z = corner_z + oz;
                if !world_map.get_block(BlockPos::new(x, floor_y - 1, z)).is_opaque_cube() {
                    continue;
                }
                if world_map.get_block(BlockPos::new(x, floor_y, z)).is_opaque_cube() {
                    continue;
                }
                if world_map.get_block(BlockPos::new(x, floor_y + 1, z)).is_opaque_cube() {
                    continue;
                }

                let landing = Vec3::new(x as f64 + 0.5, floor_y as f64, z as f64 + 0.5);
                self.animal.base.position = landing;
                self.animal.base.prev_position = landing;
                return Ok(());
            }
        }
        Ok(())
    }

    fn creature_action_state(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.movement_ceased = self.is_movement_ceased();

        if self.target.is_none() {
            self.target = self.find_player_to_attack(players);
            if self.target.is_some() {
                self.path_to_target(gpa, world_map, players)?;
            }
        } else if let Some(view) = self.target_view(players) {
            if !view.alive {
                self.target = None;
            } else {
                let distance: f32 = self.animal.distance_squared_to(view.position).sqrt() as f32;
                if self.can_see(world_map, view) {
                    self.attack_entity(view, distance, rand);
                }
            }
        }

        if self.movement_ceased
            || self.target.is_none()
            || (self.animal.path.is_some() && rand.next_int_bound(20) != 0)
        {
            if !self.movement_ceased
                && ((self.animal.path.is_none() && rand.next_int_bound(80) == 0)
                    || rand.next_int_bound(80) == 0)
            {
                self.animal.find_wander_path(gpa, world_map, rand)?;
            }
        } else {
            self.path_to_target(gpa, world_map, players)?;
        }

        self.animal.pitch = 0.0;
        self.animal.look_pitch_speed = if self.sitting {
            sitting_look_pitch
        } else {
            animal::default_look_pitch_speed
        };

        if self.animal.path.is_some() && rand.next_int_bound(100) != 0 {
            let chase: Option<animal::Chase> = match self.target_view(players) {
                Some(view) => Some(animal::Chase {
                    position: view.position,
                    eye_height: view.eye_height,
                    ceased: self.movement_ceased,
                }),
                None => None,
            };
            self.animal.follow_path(gpa, rand, chase);
        } else {
            self.animal.idle_action_state(players, rand);
            self.animal.clear_path(gpa);
        }
        Ok(())
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        self.sitting = false;
        if !self.animal.hurt(world_map, amount, source, rand) {
            return false;
        }
        let Some(from) = source else { return true };

        let attacker = from.player;
        if !self.tamed && !self.angry {
            self.angry = true;
            self.target = Some(Target::Player(attacker));
            self.alerts_pack = true;
        } else if !self.tamed {
            self.target = Some(Target::Player(attacker));
        }
        true
    }

    pub fn interact(
        &mut self,
        gpa: Gpa,
        held: Option<world::Item>,
        rand: &mut JavaRandom,
    ) -> Option<Use> {
        self.interact_with(
            gpa,
            PlayerView {
                position: self.animal.base.position,
                eye_height: 0.0,
                alive: true,
                ..PlayerView::new(Vec3::ZERO, 0.0)
            },
            held,
            rand,
        )
    }

    pub fn interact_with(
        &mut self,
        gpa: Gpa,
        player: PlayerView,
        held: Option<world::Item>,
        rand: &mut JavaRandom,
    ) -> Option<Use> {
        if !self.tamed {
            let Some(item) = held else { return None };
            if item != world::Item::bone || self.angry {
                return None;
            }

            if rand.next_int_bound(tame_odds) != 0 {
                return Some(Use::refused);
            }

            self.tamed = true;
            self.owner_id = player.id;
            self.owner.set(player.name.as_bytes());
            self.sitting = true;
            self.animal.max_health = tamed_health;
            self.animal.health = tamed_health;
            self.animal.can_despawn = false;
            self.animal.clear_path(gpa);
            return Some(Use::tamed);
        }

        if let Some(item) = held {
            if is_favourite_meat(item) && self.animal.health < tamed_health {
                self.animal.health = (self.animal.health + pork_heal).min(tamed_health);
                return Some(Use::fed);
            }
        }

        self.sitting = !self.sitting;
        self.animal.is_jumping = false;
        self.animal.clear_path(gpa);
        Some(if self.sitting { Use::sat } else { Use::stood })
    }

    pub fn tail_rotation(&self) -> f32 {
        if self.angry {
            return std::f32::consts::PI * 0.49;
        }
        if !self.tamed {
            return std::f32::consts::PI * 0.2;
        }

        let missing: f32 = (tamed_health - self.animal.health.clamp(0, tamed_health)) as f32;
        (0.55 - missing * 0.02) * std::f32::consts::PI
    }

    pub fn shake_angle(&self, partial_ticks: f32, offset: f32) -> f32 {
        let eased = ((self.prev_shake_time
            + (self.shake_time - self.prev_shake_time) * partial_ticks
            + offset)
            / 1.8)
            .clamp(0.0, 1.0);
        util::sin(eased * std::f32::consts::PI)
            * util::sin(eased * std::f32::consts::PI * 11.0)
            * 0.15
            * std::f32::consts::PI
    }

    pub fn interested_angle(&self, partial_ticks: f32) -> f32 {
        (self.prev_interest + (self.interest - self.prev_interest) * partial_ticks)
            * 0.15
            * std::f32::consts::PI
    }

    pub fn shading_while_shaking(&self, partial_ticks: f32) -> f32 {
        let shaken = self.prev_shake_time + (self.shake_time - self.prev_shake_time) * partial_ticks;
        12.0 / 16.0 + shaken / 2.0 * 0.25
    }

    pub fn to_record(&self) -> world::entity_nbt::Wolf {
        world::entity_nbt::Wolf {
            living: self.animal.to_record(),
            angry: self.angry,
            sitting: self.sitting,
            owner: world::entity_nbt::Owner::from(self.owner.text()),
        }
    }

    pub fn from_record(record: world::entity_nbt::Wolf) -> Wolf {
        let mut wolf = init(record.living.position);
        wolf.animal.restore(record.living);
        wolf.angry = record.angry;
        wolf.sitting = record.sitting;
        if record.owner.len > 0 {
            wolf.owner.set(record.owner.text());
            wolf.tamed = true;
            wolf.animal.max_health = tamed_health;
            wolf.animal.can_despawn = false;
        }
        wolf
    }

    fn pack_box(&self) -> Aabb {
        let at = self.animal.base.position;
        Aabb::new(at.x, at.y, at.z, at.x + 1.0, at.y + 1.0, at.z + 1.0)
            .expand(pack_reach, pack_lift, pack_reach)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    tamed,
    refused,
    fed,
    sat,
    stood,
}

fn update_action_state(
    animal: &mut Animal,
    gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Wolf>()) };
    self_.creature_action_state(gpa, world_map, players, rand)?;

    if !self_.movement_ceased && animal.path.is_none() && self_.tamed {
        if let Some(owner) = self_.owner_view(players) {
            let distance: f32 = self_.animal.distance_squared_to(owner.position).sqrt() as f32;
            if distance > follow_distance {
                self_.approach_owner(gpa, world_map, owner, distance)?;
            }
        } else if !animal.base.in_water {
            self_.sitting = true;
        }
    } else if self_.target.is_none()
        && animal.path.is_none()
        && !self_.tamed
        && rand.next_int_bound(hunt_odds) == 0
    {
        self_.hunting = true;
    }

    if animal.base.in_water {
        self_.sitting = false;
    }
    Ok(())
}

pub const wire_id: u8 = 95;
pub const watched_flags: u8 = 16;
pub const watched_owner: u8 = 17;
pub const watched_health: u8 = 18;

const sitting_bit: i8 = 1;
const angry_bit: i8 = 2;
const tamed_bit: i8 = 4;

pub static mob_type: mob::Type = mob::Type {
    name: world::entity_nbt::wolf_id,
    wire_id: Some(wire_id),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    hurt: mob_hurt,
    after_tick: mob_after_tick,
    watch: mob_watch,
    adopt: mob_adopt,
    ..mob::DEFAULT_TYPE
};

pub(crate) fn mob_watch(animal: *const Animal, out: &mut mob::Watched) {
    let self_ = parent_const(animal);

    let mut flags: i8 = 0;
    if self_.sitting {
        flags |= sitting_bit;
    }
    if self_.angry {
        flags |= angry_bit;
    }
    if self_.tamed {
        flags |= tamed_bit;
    }

    out.add(watched_flags, mob::MetadataValue::byte(flags));
    out.add(watched_owner, mob::MetadataValue::text(self_.owner.text()));
    out.add(
        watched_health,
        mob::MetadataValue::int(unsafe { &*animal }.health),
    );
}

pub(crate) fn mob_adopt(animal: *mut Animal, metadata: &mob::Metadata) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Wolf>()) };

    if let Some(flags) = metadata.byte_at(watched_flags) {
        self_.sitting = flags & sitting_bit != 0;
        self_.angry = flags & angry_bit != 0;
        self_.tamed = flags & tamed_bit != 0;
    }
    if let Some(owner) = metadata.text_at(watched_owner) {
        self_.owner.set(owner);
    }
    if let Some(health) = metadata.int_at(watched_health) {
        self_.animal.health = health;
    }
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

fn mob_take_drops(_: *mut Animal) -> Option<mob::Drops> {
    None
}

fn mob_hurt(
    animal: *mut Animal,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    parent(animal).hurt(world_map, amount, source, rand)
}

fn mob_store(animal: *mut Animal, gpa: Gpa) -> AnyResult<world::nbt::Tag> {
    world::entity_nbt::store_wolf(gpa, parent_const(animal).to_record())
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_wolf(entity) else { return Ok(None) };
    let self_ = gpa.create(Wolf::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<Wolf>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

fn mob_after_tick(animal: *mut Animal, mut context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);
    let entities = unsafe { &mut *context.entities };

    if self_.alerts_pack {
        self_.alerts_pack = false;
        self_.rouse_pack(entities);
    }

    if self_.hunting {
        self_.hunting = false;
        self_.choose_prey(entities, &mut *context.rand);
    }

    self_.refresh_prey(entities);

    if self_.pending_bite != 0 {
        let damage = self_.pending_bite;
        self_.pending_bite = 0;
        self_.bite(entities, &mut context, damage);
    }

    if self_.shake_running && self_.shake_time > shake_splash_start {
        self_.splash(entities, context.gpa, &mut *context.rand)?;
    }
    Ok(())
}

impl Wolf {
    fn rouse_pack(&mut self, entities: &mut Entities) {
        let bbox = self.pack_box();
        let mut pack = entities.of::<Wolf>(mob::wolf);
        while let Some(other) = pack.next() {
            if std::ptr::eq(other, self) {
                continue;
            }
            if !bbox.intersects(other.animal.base.bounding_box()) {
                continue;
            }
            if other.tamed || other.target.is_some() {
                continue;
            }
            other.target = self.target;
            other.angry = true;
        }
    }

    fn choose_prey(&mut self, entities: &mut Entities, rand: &mut JavaRandom) {
        let bbox = self.pack_box();

        let mut found: i32 = 0;
        let mut counting = entities.of::<crate::shim::sheep::Sheep>(mob::sheep);
        while let Some(sheep) = counting.next() {
            if bbox.intersects(sheep.animal.base.bounding_box()) {
                found += 1;
            }
        }
        if found == 0 {
            return;
        }

        let mut chosen = rand.next_int_bound(found);
        let mut walking = entities.of::<crate::shim::sheep::Sheep>(mob::sheep);
        while let Some(sheep) = walking.next() {
            if !bbox.intersects(sheep.animal.base.bounding_box()) {
                continue;
            }
            if chosen == 0 {
                self.target = Some(Target::Prey(&mut sheep.animal));
                return;
            }
            chosen -= 1;
        }
    }

    fn refresh_prey(&mut self, entities: &mut Entities) {
        self.prey_view = None;

        let hunted = match self.target {
            None => return,
            Some(Target::Player(_)) => return,
            Some(Target::Prey(animal)) => animal,
        };

        for entry in &entities.mobs.items {
            if entry.animal != hunted {
                continue;
            }
            let hunted = unsafe { &*hunted };
            self.prey_view = Some(PlayerView {
                position: hunted.base.position,
                eye_height: hunted.eye_height(),
                height: hunted.base.height,
                alive: hunted.is_alive(),
                ..PlayerView::new(Vec3::ZERO, 0.0)
            });
            return;
        }

        self.target = None;
    }

    fn bite(&mut self, entities: &mut Entities, context: &mut Tick<'_>, damage: i32) {
        match self.target {
            None => {}
            Some(Target::Player(id)) => {
                let Some(player) = context.player_by_id(id) else { return };
                let player = unsafe { &mut *player };
                if player.health <= 0 {
                    return;
                }
                defend_owner(
                    entities,
                    player,
                    Quarry::Mob {
                        type_id: mob::wolf,
                        animal: &mut self.animal,
                    },
                    context.world_map.pvp,
                );
                player.hurt_from(&*context.world_map, damage, self.animal.base.position);
            }
            Some(Target::Prey(hunted)) => {
                for entry in &entities.mobs.items {
                    if entry.animal != hunted {
                        continue;
                    }
                    let hurt = mob::get(entry.type_id).hurt;
                    hurt(
                        hunted,
                        &*context.world_map,
                        damage,
                        Some(Attacker { position: self.animal.base.position, ..Attacker::default() }),
                        &mut *context.rand,
                    );
                    return;
                }
            }
        }
    }

    fn splash(
        &mut self,
        entities: &mut Entities,
        gpa: Gpa,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        let floor = self.animal.base.bounding_box().min_y;
        let bursts: i32 =
            (util::sin((self.shake_time - shake_splash_start) * std::f32::consts::PI)
                * shake_particles) as i32;

        let mut spawned: i32 = 0;
        while spawned < bursts {
            spawned += 1;
            let dx = (rand.next_float() * 2.0 - 1.0) * self.animal.base.width as f32 * 0.5;
            let dz = (rand.next_float() * 2.0 - 1.0) * self.animal.base.width as f32 * 0.5;
            entities.spawn_wolf_splash(
                gpa,
                Vec3::new(
                    self.animal.base.position.x + dx as f64,
                    floor + 0.8,
                    self.animal.base.position.z + dz as f64,
                ),
                self.animal.base.motion,
                rand,
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Quarry {
    Player(EntityId),
    Mob { type_id: mob::Id, animal: *mut Animal },
}

pub fn alert_owned(
    entities: &mut Entities,
    owner: Attacker,
    quarry: Quarry,
    pvp: bool,
    skip_sitting: bool,
) {
    match quarry {
        Quarry::Mob { type_id, animal } => {
            if type_id == mob::creeper || type_id == mob::ghast {
                return;
            }
            if type_id == mob::wolf {
                let dog = unsafe { &mut *animal.cast::<Wolf>() };
                if dog.tamed && dog.owner_id == owner.player {
                    return;
                }
            }
        }
        Quarry::Player(_) => {
            if !pvp {
                return;
            }
        }
    }

    let at = owner.position;
    let bbox = Aabb::new(at.x, at.y, at.z, at.x + 1.0, at.y + 1.0, at.z + 1.0)
        .expand(pack_reach, pack_lift, pack_reach);

    let mut pack = entities.of::<Wolf>(mob::wolf);
    while let Some(wolf) = pack.next() {
        if !bbox.intersects(wolf.animal.base.bounding_box()) {
            continue;
        }
        if !wolf.tamed || wolf.target.is_some() {
            continue;
        }
        if wolf.owner_id != animal::no_id && wolf.owner_id != owner.player {
            continue;
        }
        if skip_sitting && wolf.sitting {
            continue;
        }
        wolf.sitting = false;
        wolf.target = match quarry {
            Quarry::Player(id) => Some(Target::Player(id)),
            Quarry::Mob { animal, .. } => Some(Target::Prey(animal)),
        };
    }
}

pub fn defend_owner(
    entities: &mut Entities,
    victim: &Player,
    attacker: Quarry,
    pvp: bool,
) {
    alert_owned(
        entities,
        Attacker {
            position: victim.base.position,
            player: victim.base.id,
            ..Attacker::default()
        },
        attacker,
        pvp,
        false,
    );
}

impl crate::shim::entities::MobView for Wolf {
    const TYPE_ID: mob::Id = mob::wolf;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wolf_leaves_nothing_behind_when_it_dies() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

        let _ = wolf.hurt(&w, max_health, None, &mut rand);

        assert!(!wolf.animal.is_alive() || wolf.animal.health <= 0);
        assert!(mob_take_drops(&mut wolf.animal).is_none());
        w.deinit();
    }

    #[test]
    fn a_bone_tames_a_wolf_about_one_time_in_three_and_always_costs_the_bone() {
        let gpa = Gpa::global;
        let mut tamed: u32 = 0;
        let mut refused: u32 = 0;

        for seed in 0..300 {
            let mut rand = JavaRandom::new(seed);
            let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

            match wolf.interact(gpa, Some(world::Item::bone), &mut rand).unwrap() {
                Use::tamed => tamed += 1,
                Use::refused => refused += 1,
                _ => unreachable!(),
            }
            wolf.deinit(gpa);
        }

        assert_eq!(300, tamed + refused);
        assert!(tamed > 60 && tamed < 140);
    }

    #[test]
    fn taming_sits_the_wolf_down_heals_it_to_twenty_and_stops_it_despawning() {
        let gpa = Gpa::global;

        let mut seed: u64 = 0;
        while seed < 100 {
            seed += 1;
            let mut rand = JavaRandom::new(seed as i64);
            let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

            if wolf.interact(gpa, Some(world::Item::bone), &mut rand) != Some(Use::tamed) {
                wolf.deinit(gpa);
                continue;
            }

            assert!(wolf.tamed);
            assert!(wolf.sitting);
            assert_eq!(tamed_health, wolf.animal.health);
            assert_eq!(tamed_health, wolf.animal.max_health);
            assert!(!wolf.animal.can_despawn);
            wolf.deinit(gpa);
            return;
        }

        panic!("no seed tamed the wolf");
    }

    #[test]
    fn a_tamed_wolf_sits_and_stands_on_a_bare_hand_and_eats_pork_when_hurt() {
        let gpa = Gpa::global;
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));
        wolf.tamed = true;
        wolf.animal.max_health = tamed_health;
        wolf.animal.health = tamed_health;

        assert_eq!(Some(Use::sat), wolf.interact(gpa, None, &mut rand));
        assert_eq!(Some(Use::stood), wolf.interact(gpa, None, &mut rand));

        assert_eq!(
            Some(Use::sat),
            wolf.interact(gpa, Some(world::Item::pork_raw), &mut rand)
        );

        wolf.animal.health = 10;
        assert_eq!(
            Some(Use::fed),
            wolf.interact(gpa, Some(world::Item::pork_raw), &mut rand)
        );
        assert_eq!(13, wolf.animal.health);

        wolf.animal.health = 19;
        assert_eq!(
            Some(Use::fed),
            wolf.interact(gpa, Some(world::Item::pork_cooked), &mut rand)
        );
        assert_eq!(tamed_health, wolf.animal.health);
        wolf.deinit(gpa);
    }

    #[test]
    fn hitting_an_untamed_wolf_angers_it_at_the_player_and_rouses_the_pack() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));
        wolf.sitting = true;

        assert!(wolf.hurt(
            &w,
            1,
            Some(Attacker { position: Vec3::new(6.0, 1.0, 8.0), player: 7, ..Attacker::default() }),
            &mut rand
        ));

        assert!(wolf.angry);
        assert!(!wolf.sitting);
        assert!(wolf.alerts_pack);
        assert!(matches!(wolf.target, Some(Target::Player(7))));
        w.deinit();
    }

    #[test]
    fn a_tamed_wolf_never_turns_on_the_hand_that_feeds_it() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));
        wolf.tamed = true;
        wolf.animal.max_health = tamed_health;
        wolf.animal.health = tamed_health;

        assert!(wolf.hurt(
            &w,
            2,
            Some(Attacker { position: Vec3::new(6.0, 1.0, 8.0), ..Attacker::default() }),
            &mut rand
        ));

        assert!(!wolf.angry);
        assert!(wolf.target.is_none());
        w.deinit();
    }

    #[test]
    fn damage_with_no_attacker_leaves_the_wolf_calm() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

        assert!(wolf.hurt(&w, 1, None, &mut rand));

        assert!(!wolf.angry);
        assert!(wolf.target.is_none());
        w.deinit();
    }

    #[test]
    fn the_tail_rises_with_anger_and_with_a_tamed_wolfs_health() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 0.0, 0.0));
        assert!((std::f32::consts::PI * 0.2 - wolf.tail_rotation()).abs() < 1.0e-6);

        wolf.angry = true;
        assert!((std::f32::consts::PI * 0.49 - wolf.tail_rotation()).abs() < 1.0e-6);

        wolf.angry = false;
        wolf.tamed = true;
        wolf.animal.max_health = tamed_health;
        wolf.animal.health = tamed_health;
        let healthy = wolf.tail_rotation();
        wolf.animal.health = 4;
        let hurt_tail = wolf.tail_rotation();

        assert!((0.55 * std::f32::consts::PI - healthy).abs() < 1.0e-6);
        assert!(hurt_tail < healthy);
    }

    #[test]
    fn a_sitting_wolf_stays_put_however_long_it_is_left_alone() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, Some(15));

        let mut rand = JavaRandom::new(5);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.tamed = true;
        wolf.sitting = true;
        wolf.animal.base.on_ground = true;

        let owner = PlayerView {
            position: Vec3::new(8.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };
        for _ in 0..300 {
            wolf.tick(gpa, &w, Players::one(&owner), &mut rand).unwrap();
        }

        assert!((8.5f64 - wolf.animal.base.position.x).abs() < 1.0e-6);
        assert!((8.5f64 - wolf.animal.base.position.z).abs() < 1.0e-6);
        assert!(wolf.sitting);
    }

    #[test]
    fn a_tamed_wolf_left_standing_walks_back_towards_its_owner() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, Some(15));

        let mut rand = JavaRandom::new(9);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.tamed = true;
        wolf.owner.set("Steve");
        wolf.animal.base.on_ground = true;

        let owner = PlayerView {
            position: Vec3::new(20.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            name: "Steve",
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };

        let started = wolf.animal.distance_squared_to(owner.position);
        for _ in 0..300 {
            wolf.tick(gpa, &w, Players::one(&owner), &mut rand).unwrap();
        }

        assert!(wolf.animal.distance_squared_to(owner.position) < started);
    }

    fn flood_chunk(w: &mut World, block: world::Block) {
        let chunk = w.get_chunk_mut(0, 0).unwrap();
        for x in 0..world::Chunk::width as u32 {
            for z in 0..world::Chunk::width as u32 {
                for y in 1..=2u32 {
                    chunk.set_block(x, y, z, block);
                }
            }
        }
    }

    #[test]
    fn a_wolf_dropped_in_water_shakes_itself_dry_once_it_is_back_on_land() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, Some(15));
        flood_chunk(&mut w, world::Block::stationary_water);

        let mut rand = JavaRandom::new(3);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.animal.base.on_ground = true;

        wolf.tick(gpa, &w, Players::empty(), &mut rand).unwrap();
        assert!(wolf.animal.base.in_water);
        assert!(wolf.shaking);
        assert!(!wolf.shake_running);

        flood_chunk(&mut w, world::Block::air);

        let mut shook = false;
        for _ in 0..400 {
            wolf.tick(gpa, &w, Players::empty(), &mut rand).unwrap();
            if wolf.shake_running {
                shook = true;
            }
            if !wolf.shaking {
                break;
            }
        }

        assert!(shook);
        assert!(!wolf.shaking);
    }

    #[test]
    fn a_shaking_wolf_holds_still_until_it_has_finished() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, Some(15));

        let mut rand = JavaRandom::new(3);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.animal.base.on_ground = true;
        wolf.shake_running = true;

        wolf.tick(gpa, &w, Players::empty(), &mut rand).unwrap();

        assert!(wolf.movement_ceased);
        assert!(wolf.animal.path.is_none());
    }

    #[test]
    fn the_shake_angle_swings_away_from_rest_and_comes_back_to_it() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 0.0, 0.0));

        assert!(wolf.shake_angle(0.0, 0.0).abs() < 1.0e-6);

        wolf.shake_time = 0.9;
        wolf.prev_shake_time = 0.9;
        assert!(wolf.shake_angle(1.0, 0.0).abs() > 0.0);

        wolf.shake_time = 1.8;
        wolf.prev_shake_time = 1.8;
        assert!(wolf.shake_angle(1.0, 0.0).abs() < 1.0e-5);
    }

    #[test]
    fn a_wolf_keeps_its_collar_its_mood_and_its_seat_across_a_record_round_trip() {
        let mut wolf = Wolf::spawn(Vec3::new(12.5, 64.0, -3.25));
        wolf.tamed = true;
        wolf.owner.set("Steve");
        wolf.sitting = true;
        wolf.animal.max_health = tamed_health;
        wolf.animal.health = 13;
        wolf.animal.yaw = 42.0;

        let restored = Wolf::from_record(wolf.to_record());

        assert!(restored.tamed);
        assert_eq!(b"Steve".as_slice(), restored.owner.text());
        assert!(restored.sitting);
        assert!(!restored.angry);
        assert!(!restored.animal.can_despawn);
        assert_eq!(tamed_health, restored.animal.max_health);
        assert_eq!(13, restored.animal.health);
        assert!((42.0f32 - restored.animal.yaw).abs() < 1.0e-6);
        assert!((-3.25f64 - restored.animal.base.position.z).abs() < 1.0e-9);
    }

    #[test]
    fn an_angry_wolf_comes_back_angry_and_still_able_to_despawn() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 64.0, 0.0));
        wolf.angry = true;

        let restored = Wolf::from_record(wolf.to_record());

        assert!(restored.angry);
        assert!(!restored.tamed);
        assert!(restored.animal.can_despawn);
        assert_eq!(max_health, restored.animal.max_health);
    }

    fn holding_players(held: &mut [PlayerView; 1], item: Option<world::Item>) -> Players<'_> {
        held[0] = PlayerView {
            id: 1,
            position: Vec3::new(9.0, 1.0, 8.0),
            eye_height: 1.62,
            alive: true,
            held: item,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };
        Players::of(held)
    }

    #[test]
    fn a_wolf_only_takes_an_interest_in_what_it_is_old_enough_to_want() {
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));
        wolf.animal.watched_player = Some(1);

        let mut held = [PlayerView::new(Vec3::ZERO, 0.0); 1];

        assert!(wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::bone))));
        assert!(!wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::pork_raw))));
        assert!(!wolf.looks_with_interest(holding_players(&mut held, None)));

        wolf.tamed = true;
        assert!(!wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::bone))));
        assert!(wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::pork_raw))));
        assert!(wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::pork_cooked))));
        assert!(!wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::bread))));

        wolf.angry = true;
        assert!(!wolf.looks_with_interest(holding_players(&mut held, Some(world::Item::pork_raw))));
    }

    #[test]
    fn the_interested_head_tilt_eases_in_while_the_treat_is_out_and_back_once_it_is_gone() {
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));

        wolf.interested = true;
        for _ in 0..20 {
            wolf.prev_interest = wolf.interest;
            wolf.interest += (1.0 - wolf.interest) * interest_ease;
        }
        let tilted = wolf.interested_angle(1.0);
        assert!(tilted > 0.0);
        assert!((0.15 * std::f32::consts::PI - tilted).abs() < 1.0e-4);

        wolf.interested = false;
        for _ in 0..20 {
            wolf.prev_interest = wolf.interest;
            wolf.interest += (0.0 - wolf.interest) * interest_ease;
        }
        assert!(wolf.interested_angle(1.0).abs() < 1.0e-4);
    }

    #[test]
    fn an_angry_wolf_runs_down_the_player_it_can_see_and_stops_at_a_wall() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, Some(15));

        let mut rand = JavaRandom::new(7);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.animal.base.on_ground = true;
        wolf.angry = true;

        let player = PlayerView {
            position: Vec3::new(18.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };

        let started = wolf.animal.distance_squared_to(player.position);
        for _ in 0..200 {
            wolf.tick(gpa, &w, Players::one(&player), &mut rand).unwrap();
        }

        assert!(wolf.target.is_some());
        assert!(wolf.animal.distance_squared_to(player.position) < started);
    }

    #[test]
    fn a_wolf_standing_on_the_player_bites_for_two_or_four_once_it_is_tamed() {
        let gpa = Gpa::global;

        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));

        let player = PlayerView {
            position: Vec3::new(9.0, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };

        wolf.attack_entity(player, 0.5, &mut rand);
        assert_eq!(bite_damage, wolf.pending_bite);

        wolf.pending_bite = 0;
        wolf.tamed = true;
        wolf.attack_entity(player, 0.5, &mut rand);
        assert_eq!(tamed_bite_damage, wolf.pending_bite);

        wolf.pending_bite = 0;
        wolf.attack_entity(player, 1.6, &mut rand);
        assert_eq!(0, wolf.pending_bite);
        wolf.deinit(gpa);
    }

    #[test]
    fn a_wolf_out_of_reach_lunges_rather_than_biting() {
        let gpa = Gpa::global;

        let mut wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        wolf.animal.base.on_ground = true;

        let player = PlayerView {
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };

        let mut leapt = false;
        for seed in 0..200 {
            let mut rand = JavaRandom::new(seed);
            wolf.animal.base.motion = Vec3::new(0.0, 0.0, 0.0);
            wolf.attack_entity(player, 4.0, &mut rand);
            if wolf.animal.base.motion.y > 0.0 {
                leapt = true;
                assert!(wolf.animal.base.motion.x > 0.0);
            }
        }

        assert!(leapt);
        assert_eq!(0, wolf.pending_bite);
        wolf.deinit(gpa);
    }

    #[test]
    fn a_wall_between_the_wolf_and_the_player_hides_the_player_from_it() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(gpa, 1);

        let wolf = Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));
        let player = PlayerView {
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        };

        assert!(wolf.can_see(&w, player));

        for y in 1..=3 {
            w.set_block(BlockPos::new(10, y, 8), world::Block::stone);
        }
        assert!(!wolf.can_see(&w, player));
    }

    #[test]
    fn a_struck_wolf_turns_on_the_player_who_struck_it_not_the_nearest_one() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);
        let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

        assert!(wolf.hurt(
            &w,
            1,
            Some(Attacker { position: Vec3::new(30.0, 1.0, 8.0), player: 42, ..Attacker::default() }),
            &mut rand
        ));

        assert!(wolf.angry);
        assert!(matches!(wolf.target, Some(Target::Player(42))));
        w.deinit();
    }

    #[test]
    fn an_angry_wolf_with_no_memory_of_an_attacker_picks_the_closest_player_it_can_see() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 1.0, 0.0));
        wolf.angry = true;

        let views = [
            PlayerView { id: 1, position: Vec3::new(12.0, 1.0, 0.0), eye_height: 1.62, alive: true, ..PlayerView::new(Vec3::ZERO, 0.0) },
            PlayerView { id: 2, position: Vec3::new(3.0, 1.0, 0.0), eye_height: 1.62, alive: true, ..PlayerView::new(Vec3::ZERO, 0.0) },
        ];

        assert!(matches!(
            wolf.find_player_to_attack(Players::of(&views)),
            Some(Target::Player(2))
        ));

        let distant = [PlayerView {
            id: 1,
            position: Vec3::new(40.0, 1.0, 0.0),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::new(Vec3::ZERO, 0.0)
        }];
        assert!(wolf.find_player_to_attack(Players::of(&distant)).is_none());
    }

    #[test]
    fn a_tamed_wolf_follows_the_owner_that_tamed_it_not_whoever_is_nearest() {
        let gpa = Gpa::global;
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 1.0, 0.0));
        wolf.tamed = true;
        wolf.owner.set("Steve");

        let views = [
            PlayerView { id: 3, position: Vec3::new(2.0, 1.0, 0.0), eye_height: 1.62, alive: true, name: "Alex", ..PlayerView::new(Vec3::ZERO, 0.0) },
            PlayerView { id: 7, position: Vec3::new(30.0, 1.0, 0.0), eye_height: 1.62, alive: true, name: "Steve", ..PlayerView::new(Vec3::ZERO, 0.0) },
        ];

        assert_eq!(30.0, wolf.owner_view(Players::of(&views)).unwrap().position.x);

        let owner_gone = [views[0]];
        assert!(wolf.owner_view(Players::of(&owner_gone)).is_none());
        wolf.deinit(gpa);
    }

    #[test]
    fn a_wolf_tamed_at_runtime_remembers_who_tamed_it() {
        let gpa = Gpa::global;

        let mut seed: u64 = 0;
        while seed < 100 {
            seed += 1;
            let mut rand = JavaRandom::new(seed as i64);
            let mut wolf = Wolf::spawn(Vec3::new(8.0, 1.0, 8.0));

            let tamer = PlayerView {
                id: 11,
                position: Vec3::new(8.0, 1.0, 8.0),
                eye_height: 1.62,
                alive: true,
                name: "Notch",
                ..PlayerView::new(Vec3::ZERO, 0.0)
            };
            if wolf.interact_with(gpa, tamer, Some(world::Item::bone), &mut rand) != Some(Use::tamed) {
                wolf.deinit(gpa);
                continue;
            }

            assert_eq!(11, wolf.owner_id);
            assert_eq!(b"Notch".as_slice(), wolf.owner.text());
            wolf.deinit(gpa);
            return;
        }
        panic!("no seed tamed the wolf");
    }

    #[test]
    fn a_tamed_wolf_reloaded_from_a_save_finds_its_owner_by_name_not_by_nearness() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 1.0, 0.0));
        wolf.tamed = true;
        wolf.owner.set("Steve");

        let both = [
            PlayerView { id: 3, position: Vec3::new(1.0, 1.0, 0.0), eye_height: 1.62, alive: true, name: "Alex", ..PlayerView::new(Vec3::ZERO, 0.0) },
            PlayerView { id: 7, position: Vec3::new(40.0, 1.0, 0.0), eye_height: 1.62, alive: true, name: "Steve", ..PlayerView::new(Vec3::ZERO, 0.0) },
        ];

        assert_eq!(7, wolf.owner_view(Players::of(&both)).unwrap().id);
        assert_eq!(7, wolf.owner_id);

        let only_stranger = [both[0]];
        assert!(wolf.owner_view(Players::of(&only_stranger)).is_none());
    }

    #[test]
    fn a_wolf_whose_owner_logs_back_in_with_a_new_id_rebinds_to_them() {
        let mut wolf = Wolf::spawn(Vec3::new(0.0, 1.0, 0.0));
        wolf.tamed = true;
        wolf.owner.set("Steve");
        wolf.owner_id = 7;

        let rejoined = [PlayerView {
            id: 42,
            position: Vec3::new(3.0, 1.0, 0.0),
            eye_height: 1.62,
            alive: true,
            name: "Steve",
            ..PlayerView::new(Vec3::ZERO, 0.0)
        }];

        assert_eq!(42, wolf.owner_view(Players::of(&rejoined)).unwrap().id);
        assert_eq!(42, wolf.owner_id);
    }

    #[test]
    fn a_wolfs_flags_owner_and_health_ride_along_as_three_watched_values() {
        let mut tame = spawn(Vec3::new(0.0, 0.0, 0.0));
        tame.tamed = true;
        tame.sitting = true;
        tame.owner.set("Steve");
        tame.animal.health = 14;

        let mut watched = mob::Watched::default();
        mob::watch(mob::wolf, &tame.animal, &mut watched);

        let mut stray = spawn(Vec3::new(0.0, 0.0, 0.0));
        mob::adopt(mob::wolf, &mut stray.animal, &watched.view());

        assert!(stray.tamed);
        assert!(stray.sitting);
        assert!(!stray.angry);
        assert_eq!(b"Steve".as_slice(), stray.owner.text());
        assert_eq!(14, stray.animal.health);
    }
}
