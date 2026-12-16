//! PORT-STUB: minimal extraction of `src/game/entity/Animal.zig` covering
//! exactly what `Chicken`, `Cow`, `Pig` and `Sheep` use.
//!
//! The full AI, pathfinding, world collision and movement live in
//! `Animal.zig` and `src/game/Entity.zig`, which are being ported in parallel;
//! this crate must not depend on them. What is kept here:
//! - the `Entity` base fields the animal modules read (`position`, `motion`,
//!   `on_ground`, `remote`, ...),
//! - `spawn`, `deinit`, `isAlive`, `playSound`, `hurt` (ported operation for
//!   operation, including every `JavaRandom` draw), `toRecord`/`restore`,
//! - a `tick` that keeps the bookkeeping but stubs the world simulation
//!   (documented at the method).

use rosebed_core::math::Vec3;

use super::Error;
use super::assets::{self, Sound};
use super::mob;
use super::world::{self, JavaRandom, World};

pub type EntityId = u32;
pub const NO_ID: EntityId = 0;

pub const PASSIVE_TALK_INTERVAL: i32 = 120;
pub const DEFAULT_TALK_INTERVAL: i32 = 80;
pub const DEFAULT_SOUND_VOLUME: f32 = 1.0;
pub const DEFAULT_MAX_HEALTH: i32 = 10;
pub const DEFAULT_STEP_HEIGHT: f64 = 0.5;
pub const MAX_AIR: i32 = 300;
pub const EYE_HEIGHT_FRACTION: f64 = 0.85;
pub const HURT_RESISTANCE_TICKS: i32 = 20;
pub const DEATH_TICKS: i32 = 20;

const BURN_DAMAGE: i32 = 1;
const FIREPROOF_COOLING: i32 = 4;
const KNOCKBACK_STRENGTH: f64 = 0.4;

/// PORT-STUB: only the fields the ported animal modules touch; the real
/// `Entity` is `src/game/Entity.zig`, ported as `rosebed-entity`.
#[derive(Clone, Debug)]
pub struct Entity {
    pub id: EntityId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub blocked_horizontally: bool,
    pub in_water: bool,
    pub in_web: bool,
    pub sneaking: bool,
    pub triggers_walking: bool,
    pub distance_walked: f32,
    pub prev_distance_walked: f32,
    pub next_step_distance: i32,
    pub stepped_on: Option<[i32; 3]>,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
    pub y_size: f64,
    pub remote: Option<Remote>,
}

impl Entity {
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            on_ground: false,
            blocked_horizontally: false,
            in_water: false,
            in_web: false,
            sneaking: false,
            triggers_walking: true,
            distance_walked: 0.0,
            prev_distance_walked: 0.0,
            next_step_distance: 1,
            stepped_on: None,
            width,
            height,
            step_height: 0.0,
            y_size: 0.0,
            remote: None,
        }
    }

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }
}

/// PORT-STUB: the server-driven remote position, reduced to the fields the
/// animal modules check (`remote != null`).
#[derive(Clone, Debug)]
pub struct Remote {
    pub position: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub increments: i32,
}

impl Default for Remote {
    fn default() -> Remote {
        Remote {
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            increments: 0,
        }
    }
}

/// The entity that last hit the animal.
#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: EntityId,
    pub mob: EntityId,
    pub mob_type: Option<mob::Id>,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: NO_ID,
            mob: NO_ID,
            mob_type: None,
        }
    }
}

/// A player the animal's AI may look at.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerView {
    pub id: EntityId,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<world::Item>,
    pub name: String,
}

impl Default for PlayerView {
    fn default() -> PlayerView {
        PlayerView {
            id: NO_ID,
            position: Vec3::ZERO,
            eye_height: 0.0,
            alive: false,
            height: 1.8,
            held: None,
            name: String::new(),
        }
    }
}

/// PORT-STUB: the original carries `views: []const PlayerView`; the Rust
/// shim owns a `Vec` so callers do not have to name a lifetime.
#[derive(Clone, Debug, Default)]
pub struct Players {
    pub views: Vec<PlayerView>,
}

impl Players {
    pub fn of(views: &[PlayerView]) -> Players {
        Players {
            views: views.to_vec(),
        }
    }

    pub fn one(view: &PlayerView) -> Players {
        Players {
            views: vec![view.clone()],
        }
    }

    pub fn closest_to(&self, position: Vec3, range: f64) -> Option<&PlayerView> {
        let mut nearest: Option<&PlayerView> = None;
        let mut nearest_distance: f64 = -1.0;
        for view in &self.views {
            let dx = view.position.x - position.x;
            let dy = view.position.y - position.y;
            let dz = view.position.z - position.z;
            let distance = dx * dx + dy * dy + dz * dz;
            if (range < 0.0 || distance < range * range)
                && (nearest_distance == -1.0 || distance < nearest_distance)
            {
                nearest_distance = distance;
                nearest = Some(view);
            }
        }
        nearest
    }

    pub fn by_id(&self, id: EntityId) -> Option<&PlayerView> {
        self.views.iter().find(|view| view.id == id)
    }

    pub fn by_name(&self, name: &str) -> Option<&PlayerView> {
        if name.is_empty() {
            return None;
        }
        self.views.iter().find(|view| view.name == name)
    }
}

/// PORT-STUB: subset of `Animal.Spec`; only the fields the animal modules set
/// or `spawn` reads are kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
    pub max_health: i32,
    pub step_height: f64,
    pub immune_to_fire: bool,
    pub takes_fall_damage: bool,
    pub living_sound: Option<Sound>,
    pub hurt_sound: Option<Sound>,
    pub death_sound: Option<Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
}

impl Spec {
    /// The original's field defaults (`width`/`height` are required there and
    /// are passed in here).
    pub const fn new(width: f64, height: f64) -> Spec {
        Spec {
            width,
            height,
            max_health: DEFAULT_MAX_HEALTH,
            step_height: DEFAULT_STEP_HEIGHT,
            immune_to_fire: false,
            takes_fall_damage: true,
            living_sound: None,
            hurt_sound: Some(assets::sounds::random::HURT),
            death_sound: Some(assets::sounds::random::HURT),
            sound_volume: DEFAULT_SOUND_VOLUME,
            talk_interval: DEFAULT_TALK_INTERVAL,
        }
    }
}

pub type OnDeath = fn(&mut Animal, &mut JavaRandom);

/// PORT-STUB: subset of `Animal`. Fields the ported modules never read are
/// omitted; the ones kept match the original's names and types.
pub struct Animal {
    pub base: Entity,
    pub max_health: i32,
    pub immune_to_fire: bool,
    pub takes_fall_damage: bool,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub limb_swing_amount: f32,
    pub health: i32,
    pub hurt_time: i32,
    pub hurt_resistance: i32,
    pub last_damage: i32,
    pub death_time: i32,
    pub attacked_at_yaw: f32,
    pub air: i32,
    pub fire: i32,
    pub fall_distance: f32,
    pub last_fall: f32,
    pub entity_age: i32,
    pub living_sound: Option<Sound>,
    pub hurt_sound: Option<Sound>,
    pub death_sound: Option<Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
    pub drowned: bool,
    pub dead: bool,
    pub killer: Option<Attacker>,
    pub on_death: OnDeath,
}

fn leave_nothing(_: &mut Animal, _: &mut JavaRandom) {}

impl Animal {
    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        let mut base = Entity::init(position, spec.width, spec.height);
        base.step_height = spec.step_height;
        Animal {
            base,
            max_health: spec.max_health,
            immune_to_fire: spec.immune_to_fire,
            takes_fall_damage: spec.takes_fall_damage,
            yaw: 0.0,
            prev_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            limb_swing_amount: 0.0,
            health: spec.max_health,
            hurt_time: 0,
            hurt_resistance: 0,
            last_damage: 0,
            death_time: 0,
            attacked_at_yaw: 0.0,
            air: MAX_AIR,
            fire: 0,
            fall_distance: 0.0,
            last_fall: 0.0,
            entity_age: 0,
            living_sound: spec.living_sound,
            hurt_sound: spec.hurt_sound,
            death_sound: spec.death_sound,
            sound_volume: spec.sound_volume,
            talk_interval: spec.talk_interval,
            drowned: false,
            dead: false,
            killer: None,
            on_death: leave_nothing,
        }
    }

    /// PORT-STUB: the original frees its pathfinder path here; pathfinding is
    /// not part of this shim.
    pub fn deinit(&mut self) {}

    pub fn is_alive(&self) -> bool {
        !self.dead && self.health > 0
    }

    pub fn eye_height(&self) -> f64 {
        self.base.height * EYE_HEIGHT_FRACTION
    }

    pub fn play_sound(&self, world_map: &World, sound: Sound, rand: &mut JavaRandom) {
        world_map.play_sound_effect(
            self.base.position,
            sound,
            self.sound_volume,
            (rand.next_float() - rand.next_float()) * 0.2 + 1.0,
        );
    }

    pub fn play_damage_sound(
        &self,
        world_map: &World,
        sound: Option<Sound>,
        rand: &mut JavaRandom,
    ) {
        let pitch = (rand.next_float() - rand.next_float()) * 0.2 + 1.0;
        let Some(sound) = sound else {
            return;
        };
        world_map.play_sound_effect(self.base.position, sound, self.sound_volume, pitch);
    }

    /// Ported operation for operation from `Animal.hurt`, including every
    /// `JavaRandom` draw, so drop randomness matches the original.
    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        if self.base.remote.is_some() {
            return false;
        }
        self.entity_age = 0;
        if self.health <= 0 {
            return false;
        }

        self.limb_swing_amount = 1.5;
        let mut reacts = true;

        if self.hurt_resistance > HURT_RESISTANCE_TICKS / 2 {
            if amount <= self.last_damage {
                return false;
            }
            self.health -= amount - self.last_damage;
            self.last_damage = amount;
            reacts = false;
        } else {
            self.last_damage = amount;
            self.hurt_resistance = HURT_RESISTANCE_TICKS;
            self.health -= amount;
            self.hurt_time = 10;
        }

        self.attacked_at_yaw = 0.0;
        if reacts {
            if let Some(from) = source {
                let mut dx = from.position.x - self.base.position.x;
                let mut dz = from.position.z - self.base.position.z;
                while dx * dx + dz * dz < 1.0e-4 {
                    dx = (rand.next_double() - rand.next_double()) * 0.01;
                    dz = (rand.next_double() - rand.next_double()) * 0.01;
                }
                self.attacked_at_yaw =
                    ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - self.yaw;
                self.knock_back(dx, dz);
            } else {
                self.attacked_at_yaw = ((rand.next_double() * 2.0) as i32 * 180) as f32;
            }
        }

        if self.health <= 0 {
            if reacts {
                self.play_damage_sound(world_map, self.death_sound, rand);
            }
            self.killer = source;
            let on_death = self.on_death;
            on_death(self, rand);
        } else if reacts {
            self.play_damage_sound(world_map, self.hurt_sound, rand);
        }
        true
    }

    fn knock_back(&mut self, dx: f64, dz: f64) {
        let distance = (dx * dx + dz * dz).sqrt();
        self.base.motion.x /= 2.0;
        self.base.motion.y /= 2.0;
        self.base.motion.z /= 2.0;
        self.base.motion.x -= dx / distance * KNOCKBACK_STRENGTH;
        self.base.motion.y += KNOCKBACK_STRENGTH;
        self.base.motion.z -= dz / distance * KNOCKBACK_STRENGTH;
        if self.base.motion.y > KNOCKBACK_STRENGTH {
            self.base.motion.y = KNOCKBACK_STRENGTH;
        }
    }

    /// PORT-STUB: the world-dependent half of `Animal.tick` (AI action state,
    /// jumping, collision movement, breathing, living sounds and the
    /// fire/water contact pass) needs `rosebed-world` and
    /// `rosebed-game-physics`, which are being ported in parallel. The
    /// bookkeeping kept here is faithful to the original.
    pub fn tick(
        &mut self,
        world_map: &World,
        _players: Players,
        rand: &mut JavaRandom,
    ) -> Result<(), Error> {
        self.base.begin_tick();
        self.drowned = false;
        self.last_fall = 0.0;

        if self.fire > 0 {
            if self.immune_to_fire {
                self.fire = (self.fire - FIREPROOF_COOLING).max(0);
            } else {
                if self.fire % 20 == 0 {
                    self.hurt(world_map, BURN_DAMAGE, None, rand);
                }
                self.fire -= 1;
            }
        }

        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }

        if self.health <= 0 {
            self.death_time += 1;
            if self.death_time > DEATH_TICKS {
                self.dead = true;
            }
        }

        self.prev_render_yaw = self.render_yaw;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;

        // PORT-STUB: `Entity.stepRemote`, the action state, jumping and
        // `moveWithHeading` are not ported.

        self.update_render_yaw();
        Ok(())
    }

    /// Port of `Entity.updateRenderYaw` for this body.
    pub fn update_render_yaw(&mut self) {
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let travelled: f32 = (dx * dx + dz * dz).sqrt() as f32;

        let mut facing = self.render_yaw;
        if travelled > 0.05 {
            facing = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
        }

        self.render_yaw += wrap_degrees(facing - self.render_yaw) * 0.3;

        let mut offset = wrap_degrees(self.yaw - self.render_yaw);
        offset = offset.clamp(-75.0, 75.0);
        self.render_yaw = self.yaw - offset;
        if offset * offset > 2500.0 {
            self.render_yaw += offset * 0.2;
        }

        while self.yaw - self.prev_yaw < -180.0 {
            self.prev_yaw -= 360.0;
        }
        while self.yaw - self.prev_yaw >= 180.0 {
            self.prev_yaw += 360.0;
        }
        while self.render_yaw - self.prev_render_yaw < -180.0 {
            self.prev_render_yaw -= 360.0;
        }
        while self.render_yaw - self.prev_render_yaw >= 180.0 {
            self.prev_render_yaw += 360.0;
        }
        while self.pitch - self.prev_pitch < -180.0 {
            self.prev_pitch -= 360.0;
        }
        while self.pitch - self.prev_pitch >= 180.0 {
            self.prev_pitch += 360.0;
        }
    }

    pub fn to_record(&self) -> world::entity_nbt::Living {
        world::entity_nbt::Living {
            position: Vec3::new(
                self.base.position.x,
                self.base.position.y + self.base.y_size,
                self.base.position.z,
            ),
            motion: self.base.motion,
            yaw: self.yaw,
            pitch: self.pitch,
            fall_distance: self.fall_distance,
            fire: self.fire as i16,
            air: self.air as i16,
            on_ground: self.base.on_ground,
            health: self.health as i16,
            hurt_time: self.hurt_time as i16,
            death_time: self.death_time as i16,
        }
    }

    pub fn restore(&mut self, record: world::entity_nbt::Living) {
        self.base.motion = record.motion;
        self.base.on_ground = record.on_ground;
        self.yaw = record.yaw;
        self.prev_yaw = record.yaw;
        self.render_yaw = record.yaw;
        self.prev_render_yaw = record.yaw;
        self.pitch = record.pitch;
        self.prev_pitch = record.pitch;
        self.fall_distance = record.fall_distance;
        self.fire = record.fire as i32;
        self.air = record.air as i32;
        self.health = record.health as i32;
        self.hurt_time = record.hurt_time as i32;
        self.death_time = record.death_time as i32;
    }
}

pub fn wrap_degrees(value: f32) -> f32 {
    let mut wrapped = value;
    while wrapped < -180.0 {
        wrapped += 360.0;
    }
    while wrapped >= 180.0 {
        wrapped -= 360.0;
    }
    wrapped
}
