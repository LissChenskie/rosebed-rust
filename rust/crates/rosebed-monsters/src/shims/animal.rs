//! PORT-STUB: local adapter carrying `src/game/entity/Animal.zig` behavior for
//! the four monster files.
//!
//! `rosebed-animal` is the real port and now speaks
//! `rosebed-world`/`rosebed-entity`, but its `Animal` stores `on_death`,
//! `action_state` and `after_move` as function pointers and exposes a
//! different API surface: `hurt` takes no death hook, the path weight is its
//! own method, and the owning mob is recovered through those pointers. The
//! four monster files and their carried-over tests are written against the
//! local API below (death-hook argument, closures for action state), so
//! swapping in `rosebed_animal::animal::Animal` would mean rewriting every
//! mob. The behavior stays in sync with the Zig original; movement, water
//! state, ladder checks and render yaw now run through the real
//! `rosebed-entity` methods.
//!
//! Covers what the four monster files (and their carried-over tests) reach of
//! a living entity: health and hurt handling, fire/water/breathing updates,
//! idle wandering, path following and the walking movement integrator.
//!
//! Ownership adaptation: Zig stores `on_death`/`action_state` function
//! pointers on `Animal` and recovers the owning mob with `@fieldParentPtr`.
//! Rust cannot do that safely, so `hurt` takes the death hook as an argument
//! and each mob calls its own action state from `tick`. The shimmed movement
//! is a simplified AABB sweep (see `shims::entity`), and the remote-controller
//! interpolation, sound-of callbacks and item pickup are not shimmed.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets;
use crate::shims::entity::{self, Entity};
use crate::shims::mob;
use crate::shims::pathfinder::{self, Path};
use crate::shims::physics;
use crate::shims::world::{self, World};
use rosebed_entity_nbt::entity_nbt;

pub const DEFAULT_HURT_SOUND: assets::Sound = assets::sounds::random::HURT;
pub const LIVING_SOUND_ROLL: i32 = 1000;
pub const DEFAULT_SOUND_VOLUME: f32 = 1.0;
pub const DEFAULT_TALK_INTERVAL: i32 = 80;
pub const PASSIVE_TALK_INTERVAL: i32 = 120;
pub const DEFAULT_MAX_HEALTH: i32 = 10;
pub const DEFAULT_STEP_HEIGHT: f64 = 0.5;
pub const MAX_AIR: i32 = 300;
pub const EYE_HEIGHT_FRACTION: f64 = 0.85;
pub const HURT_RESISTANCE_TICKS: i32 = 20;
pub const DEATH_TICKS: i32 = 20;
pub const DEFAULT_MOVE_SPEED: f32 = 0.7;
pub const DEFAULT_LOOK_PITCH_SPEED: f32 = 40.0;
pub const DEFAULT_DEATH_MAX_ROTATION: f32 = 90.0;
pub const CHASE_PATH_RANGE: f32 = 16.0;

const WANDER_RADIUS: f32 = 10.0;
const GRAVITY: f64 = 0.08;
const VERTICAL_DRAG: f64 = 0.98;
const AIR_FRICTION: f32 = 0.91;
const AIR_ACCELERATION: f32 = 0.02;
const LIQUID_ACCELERATION: f32 = 0.02;
const WATER_DRAG: f64 = 0.8;
const LAVA_DRAG: f64 = 0.5;
const LIQUID_GRAVITY: f64 = 0.02;
const LIQUID_CLIMB_OUT: f64 = 0.3;
const LIQUID_PADDLE: f64 = 0.04;
const JUMP_VELOCITY: f64 = 0.42;

const LOOK_RANGE: f64 = 8.0;
const DESPAWN_DISTANCE_SQUARED: f64 = 16384.0;
const FORGET_DISTANCE_SQUARED: f64 = 1024.0;
const PERSISTENT_AGE: i32 = 600;

const DROWN_DAMAGE: i32 = 2;
const SUFFOCATION_DAMAGE: i32 = 1;
const BURN_DAMAGE: i32 = 1;
const LAVA_DAMAGE: i32 = 4;
const VOID_DAMAGE: i32 = 4;
const LAVA_FIRE_TICKS: i32 = 600;
const FIRE_RESISTANCE: i32 = 1;
const FIREPROOF_COOLING: i32 = 4;
const VOID_FLOOR: f64 = -64.0;
const EXTINGUISH_VOLUME: f32 = 0.7;
const EXTINGUISH_PITCH_BASE: f32 = 1.6;
const SAFE_FALL_DISTANCE: f32 = 3.0;
const KNOCKBACK_STRENGTH: f64 = 0.4;

const LADDER_CLIMB_CAP: f64 = 0.15;
const LADDER_CLIMB_LIFT: f64 = 0.2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Movement {
    #[default]
    Walking,
    Flying,
    Drifting,
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerView {
    pub id: entity::Id,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<world::Item>,
    pub name: &'static [u8],
}

impl Default for PlayerView {
    fn default() -> PlayerView {
        PlayerView {
            id: entity::NO_ID,
            position: Vec3::ZERO,
            eye_height: 0.0,
            alive: false,
            height: 1.8,
            held: None,
            name: b"",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: entity::Id,
    pub mob: entity::Id,
    pub mob_type: Option<mob::Id>,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: entity::NO_ID,
            mob: entity::NO_ID,
            mob_type: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

impl<'a> Players<'a> {
    pub fn of(views: &'a [PlayerView]) -> Players<'a> {
        Players { views }
    }

    pub fn one(view: &'a PlayerView) -> Players<'a> {
        Players {
            views: std::slice::from_ref(view),
        }
    }

    pub fn closest_to(&self, position: Vec3, range: f64) -> Option<PlayerView> {
        let mut nearest: Option<PlayerView> = None;
        let mut nearest_distance: f64 = -1.0;
        for view in self.views {
            let dx = view.position.x - position.x;
            let dy = view.position.y - position.y;
            let dz = view.position.z - position.z;
            let distance = dx * dx + dy * dy + dz * dz;
            if (range < 0.0 || distance < range * range)
                && (nearest_distance == -1.0 || distance < nearest_distance)
            {
                nearest_distance = distance;
                nearest = Some(*view);
            }
        }
        nearest
    }

    pub fn by_id(&self, id: entity::Id) -> Option<PlayerView> {
        self.views.iter().copied().find(|view| view.id == id)
    }

    pub fn by_name(&self, name: &[u8]) -> Option<PlayerView> {
        if name.is_empty() {
            return None;
        }
        self.views.iter().copied().find(|view| view.name == name)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
    pub max_health: i32,
    pub step_height: f64,
    pub movement: Movement,
    pub immune_to_fire: bool,
    pub breathes_underwater: bool,
    pub takes_fall_damage: bool,
    pub move_speed: f32,
    pub eye_fraction: f64,
    pub living_sound: Option<assets::Sound>,
    pub hurt_sound: Option<assets::Sound>,
    pub death_sound: Option<assets::Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
}

impl Spec {
    pub const DEFAULT: Spec = Spec {
        width: 0.6,
        height: 1.8,
        max_health: DEFAULT_MAX_HEALTH,
        step_height: DEFAULT_STEP_HEIGHT,
        movement: Movement::Walking,
        immune_to_fire: false,
        breathes_underwater: false,
        takes_fall_damage: true,
        move_speed: DEFAULT_MOVE_SPEED,
        eye_fraction: EYE_HEIGHT_FRACTION,
        living_sound: None,
        hurt_sound: Some(DEFAULT_HURT_SOUND),
        death_sound: Some(DEFAULT_HURT_SOUND),
        sound_volume: DEFAULT_SOUND_VOLUME,
        talk_interval: DEFAULT_TALK_INTERVAL,
    };
}

impl Default for Spec {
    fn default() -> Spec {
        Spec::DEFAULT
    }
}

#[derive(Clone, Debug)]
pub struct Animal {
    pub base: Entity,
    pub max_health: i32,
    pub movement: Movement,
    pub immune_to_fire: bool,
    pub breathes_underwater: bool,
    pub takes_fall_damage: bool,
    pub move_speed: f32,
    pub eye_fraction: f64,
    pub mounted_offset: f64,
    pub look_pitch_speed: f32,
    pub can_despawn: bool,
    pub climbs_walls: bool,
    pub death_max_rotation: f32,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub prev_limb_swing_amount: f32,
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
    pub living_sound: Option<assets::Sound>,
    pub hurt_sound: Option<assets::Sound>,
    pub death_sound: Option<assets::Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
    pub living_sound_time: i32,
    pub move_strafing: f32,
    pub move_forward: f32,
    pub random_yaw_velocity: f32,
    pub is_jumping: bool,
    pub in_lava: bool,
    pub drowned: bool,
    pub dead: bool,
    pub look_ticks_left: i32,
    pub watched_player: Option<entity::Id>,
    pub path: Option<Path>,
    pub killer: Option<Attacker>,
    pub riding: entity::Id,
    pub path_weight: fn(&World, BlockPos) -> f32,
}

pub use crate::shims::entity::Id as EntityId;

#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub position: Vec3,
    pub eye_height: f64,
    pub ceased: bool,
}

impl Animal {
    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        let mut base = Entity::init(position, spec.width, spec.height);
        base.step_height = spec.step_height;
        Animal {
            base,
            max_health: spec.max_health,
            movement: spec.movement,
            immune_to_fire: spec.immune_to_fire,
            breathes_underwater: spec.breathes_underwater,
            takes_fall_damage: spec.takes_fall_damage,
            move_speed: spec.move_speed,
            eye_fraction: spec.eye_fraction,
            mounted_offset: 0.0,
            look_pitch_speed: DEFAULT_LOOK_PITCH_SPEED,
            can_despawn: true,
            climbs_walls: false,
            death_max_rotation: DEFAULT_DEATH_MAX_ROTATION,
            yaw: 0.0,
            prev_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            limb_swing: 0.0,
            limb_swing_amount: 0.0,
            prev_limb_swing_amount: 0.0,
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
            living_sound_time: 0,
            move_strafing: 0.0,
            move_forward: 0.0,
            random_yaw_velocity: 0.0,
            is_jumping: false,
            in_lava: false,
            drowned: false,
            dead: false,
            look_ticks_left: 0,
            watched_player: None,
            path: None,
            killer: None,
            riding: entity::NO_ID,
            path_weight: |_, _| 0.0,
        }
    }

    pub fn deinit(&mut self) {
        self.clear_path();
    }

    pub fn place_at(&mut self, position: Vec3) {
        self.base.position = position;
        self.base.prev_position = position;
    }

    pub fn face_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
        self.prev_yaw = yaw;
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }

    pub fn is_on_ladder(&self, world_map: &World) -> bool {
        if self.climbs_walls {
            return self.base.blocked_horizontally;
        }
        self.base.is_on_ladder(world_map)
    }

    pub fn is_alive(&self) -> bool {
        !self.dead && self.health > 0
    }

    pub fn eye_height(&self) -> f64 {
        self.base.height * self.eye_fraction
    }

    pub fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + self.eye_height(),
            self.base.position.z,
        )
    }

    pub fn distance_squared_to(&self, position: Vec3) -> f64 {
        self.base.position.distance_squared_to(position)
    }

    pub fn clear_path(&mut self) {
        if let Some(path) = &mut self.path {
            path.deinit();
        }
        self.path = None;
    }

    pub fn set_path(&mut self, found: Option<Path>) {
        self.clear_path();
        self.path = found;
    }

    pub fn path_mob(&self) -> pathfinder::Mob {
        let box_ = self.base.bounding_box();
        pathfinder::Mob {
            min_x: box_.min_x,
            min_y: box_.min_y,
            min_z: box_.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
    }

    pub fn path_towards(&mut self, world_map: &World, target: Vec3, range: f32) {
        let found = pathfinder::to_position(
            world_map,
            self.path_mob(),
            target.x,
            target.y,
            target.z,
            range,
        );
        self.set_path(found);
    }

    pub fn play_sound(&self, world_map: &World, sound: assets::Sound, rand: &mut JavaRandom) {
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
        sound: Option<assets::Sound>,
        rand: &mut JavaRandom,
    ) {
        let pitch = (rand.next_float() - rand.next_float()) * 0.2 + 1.0;
        let Some(sound) = sound else {
            return;
        };
        world_map.play_sound_effect(self.base.position, sound, self.sound_volume, pitch);
    }

    pub fn play_living_sound(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let Some(sound) = self.living_sound else {
            return;
        };
        self.play_sound(world_map, sound, rand);
    }

    /// Port of `Animal.hurt`. The Zig `self.on_death(self, rand)` hook becomes the
    /// `on_death` argument because the owning mob cannot be recovered from an
    /// embedded `Animal` in safe Rust.
    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
        on_death: impl FnOnce(&mut Animal, &mut JavaRandom),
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
                    (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - self.yaw;
                self.knock_back(dx, dz);
            } else {
                self.attacked_at_yaw = (rand.next_double() * 2.0) as i32 as f32 * 180.0;
            }
        }

        if self.health <= 0 {
            if reacts {
                self.play_damage_sound(world_map, self.death_sound, rand);
            }
            self.killer = source;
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

    fn fall(&mut self, world_map: &World, distance: f32, rand: &mut JavaRandom) {
        if !self.takes_fall_damage {
            return;
        }
        let damage = (distance - SAFE_FALL_DISTANCE).ceil() as i32;
        if damage <= 0 {
            return;
        }
        let _ = self.hurt(world_map, damage, None, rand, |_, _| {});
    }

    fn update_fall_state(&mut self, world_map: &World, dy: f64, rand: &mut JavaRandom) {
        if self.base.on_ground {
            if self.fall_distance > 0.0 {
                self.last_fall = self.fall_distance;
                self.fall(world_map, self.fall_distance, rand);
                self.fall_distance = 0.0;
            }
        } else if dy < 0.0 {
            self.fall_distance -= dy as f32;
        }
    }

    fn move_flying(&mut self, strafe: f32, forward: f32, acceleration: f32) {
        let mut scale = (strafe * strafe + forward * forward).sqrt();
        if scale < 0.01 {
            return;
        }
        if scale < 1.0 {
            scale = 1.0;
        }
        scale = acceleration / scale;

        let sideways = strafe * scale;
        let ahead = forward * scale;
        let sin = util::sin(self.yaw * std::f32::consts::PI / 180.0);
        let cos = util::cos(self.yaw * std::f32::consts::PI / 180.0);

        self.base.motion.x += (sideways * cos - ahead * sin) as f64;
        self.base.motion.z += (ahead * cos + sideways * sin) as f64;
    }

    fn move_with_heading(&mut self, world_map: &World, rand: &mut JavaRandom) {
        if self.movement == Movement::Drifting {
            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            return;
        }

        let was_on_ground = self.base.on_ground;
        let before_y = self.base.position.y;

        if self.movement == Movement::Flying {
            let friction: f32 = if self.base.on_ground {
                physics::ground_friction(
                    world_map,
                    self.base.bounding_box(),
                    self.base.position.x,
                    self.base.position.z,
                    AIR_FRICTION,
                )
            } else {
                AIR_FRICTION
            };
            self.move_flying(self.move_strafing, self.move_forward, AIR_ACCELERATION);
            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            self.base.motion.x *= friction as f64;
            self.base.motion.y *= friction as f64;
            self.base.motion.z *= friction as f64;
        } else if self.base.in_water || self.in_lava {
            let drag: f64 = if self.base.in_water {
                WATER_DRAG
            } else {
                LAVA_DRAG
            };
            self.move_flying(self.move_strafing, self.move_forward, LIQUID_ACCELERATION);
            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);

            self.base.motion.x *= drag;
            self.base.motion.y *= drag;
            self.base.motion.z *= drag;
            self.base.motion.y -= LIQUID_GRAVITY;

            let climb = self.base.motion.y + 0.6 - self.base.position.y + before_y;
            if (moved.blocked_x || moved.blocked_z)
                && crate::shims::physics::is_inside_water(
                    world_map,
                    self.base.position.x + self.base.motion.x,
                    climb,
                    self.base.position.z + self.base.motion.z,
                )
            {
                self.base.motion.y = LIQUID_CLIMB_OUT;
            }
        } else {
            let friction: f32 = if was_on_ground {
                physics::ground_friction(
                    world_map,
                    self.base.bounding_box(),
                    self.base.position.x,
                    self.base.position.z,
                    AIR_FRICTION,
                )
            } else {
                AIR_FRICTION
            };
            self.move_flying(
                self.move_strafing,
                self.move_forward,
                if was_on_ground {
                    physics::walk_acceleration(friction)
                } else {
                    AIR_ACCELERATION
                },
            );

            if self.is_on_ladder(world_map) {
                let cap = LADDER_CLIMB_CAP;
                self.base.motion.x = self.base.motion.x.clamp(-cap, cap);
                self.base.motion.z = self.base.motion.z.clamp(-cap, cap);
                self.fall_distance = 0.0;
                self.base.motion.y = self.base.motion.y.max(-cap);
            }

            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            if self.base.blocked_horizontally && self.is_on_ladder(world_map) {
                self.base.motion.y = LADDER_CLIMB_LIFT;
            }

            self.base.motion.y -= GRAVITY;
            self.base.motion.y *= VERTICAL_DRAG;
            self.base.motion.x *= friction as f64;
            self.base.motion.z *= friction as f64;
        }

        self.prev_limb_swing_amount = self.limb_swing_amount;
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let mut swing = ((dx * dx + dz * dz).sqrt() * 4.0) as f32;
        if swing > 1.0 {
            swing = 1.0;
        }
        self.limb_swing_amount += (swing - self.limb_swing_amount) * 0.4;
        self.limb_swing += self.limb_swing_amount;
    }

    pub fn face_entity(
        &mut self,
        target: Vec3,
        target_eye_height: f64,
        yaw_speed: f32,
        pitch_speed: f32,
    ) {
        let dx = target.x - self.base.position.x;
        let dz = target.z - self.base.position.z;
        let dy = (self.base.position.y + self.eye_height()) - (target.y + target_eye_height);
        let flat = (dx * dx + dz * dz).sqrt();

        let target_yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
        let target_pitch = -((dy.atan2(flat) * 180.0 / std::f64::consts::PI) as f32);

        self.pitch = -Self::turn_towards(self.pitch, target_pitch, pitch_speed);
        self.yaw = Self::turn_towards(self.yaw, target_yaw, yaw_speed);
    }

    fn turn_towards(current: f32, target: f32, limit: f32) -> f32 {
        current + entity::wrap_degrees(target - current).clamp(-limit, limit)
    }

    pub fn despawn_check(&mut self, players: Players<'_>, rand: &mut JavaRandom) {
        if !self.can_despawn {
            return;
        }
        let Some(view) = players.closest_to(self.base.position, -1.0) else {
            return;
        };
        let distance_squared = self.distance_squared_to(view.position);

        if distance_squared > DESPAWN_DISTANCE_SQUARED {
            self.dead = true;
        }

        if self.entity_age > PERSISTENT_AGE && rand.next_int_bound(800) == 0 {
            if distance_squared < FORGET_DISTANCE_SQUARED {
                self.entity_age = 0;
            } else {
                self.dead = true;
            }
        }
    }

    pub fn idle_action_state(&mut self, players: Players<'_>, rand: &mut JavaRandom) {
        self.entity_age += 1;
        self.despawn_check(players, rand);
        self.move_strafing = 0.0;
        self.move_forward = 0.0;

        if rand.next_float() < 0.02 {
            let nearby = players.closest_to(self.base.position, LOOK_RANGE);
            if let Some(nearby) = nearby.filter(|view| view.alive) {
                self.watched_player = Some(nearby.id);
                self.look_ticks_left = 10 + rand.next_int_bound(20);
            } else {
                self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
            }
        }

        let watched = self.watched_player.and_then(|id| players.by_id(id));
        if let Some(view) = watched {
            self.face_entity(view.position, view.eye_height, 10.0, self.look_pitch_speed);
            self.look_ticks_left -= 1;
            if self.look_ticks_left < 0
                || !view.alive
                || self.distance_squared_to(view.position) > LOOK_RANGE * LOOK_RANGE
            {
                self.watched_player = None;
            }
        } else {
            self.watched_player = None;
            if rand.next_float() < 0.05 {
                self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
            }
            self.yaw += self.random_yaw_velocity;
            self.pitch = 0.0;
        }

        if self.base.in_water || self.in_lava {
            self.is_jumping = rand.next_float() < 0.8;
        }
    }

    pub fn find_wander_path(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let mut best_weight: f32 = -99999.0;
        let mut best: Option<[i32; 3]> = None;

        for _ in 0..10 {
            let x = util::floor_double(self.base.position.x + rand.next_int_bound(13) as f64 - 6.0);
            let y = util::floor_double(self.base.position.y + rand.next_int_bound(7) as f64 - 3.0);
            let z = util::floor_double(self.base.position.z + rand.next_int_bound(13) as f64 - 6.0);
            let weight = (self.path_weight)(world_map, BlockPos::new(x, y, z));
            if weight > best_weight {
                best_weight = weight;
                best = Some([x, y, z]);
            }
        }

        let Some(target) = best else {
            return;
        };
        let found = pathfinder::to_block(
            world_map,
            self.path_mob(),
            BlockPos::new(target[0], target[1], target[2]),
            WANDER_RADIUS,
        );
        self.set_path(found);
    }

    pub fn follow_path(&mut self, rand: &mut JavaRandom, chase: Option<Chase>) {
        let feet_y: f64 = util::floor_double(self.base.bounding_box().min_y + 0.5) as f64;
        let reach = self.base.width * 2.0;

        let mut node: Option<Vec3> = self
            .path
            .as_ref()
            .and_then(|path| path.position(self.path_mob()));
        while let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            if dx * dx + dz * dz >= reach * reach {
                break;
            }

            if let Some(path) = &mut self.path {
                path.increment_index();
            }
            let finished = self
                .path
                .as_ref()
                .map(|path| path.is_finished())
                .unwrap_or(true);
            if finished {
                node = None;
                self.clear_path();
            } else {
                node = self
                    .path
                    .as_ref()
                    .and_then(|path| path.position(self.path_mob()));
            }
        }

        self.is_jumping = false;
        if let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            let dy = position.y - feet_y;

            let target_yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
            self.move_forward = self.move_speed;
            self.yaw += entity::wrap_degrees(target_yaw - self.yaw).clamp(-30.0, 30.0);

            if let Some(target) = chase {
                if target.ceased {
                    let to_x = target.position.x - self.base.position.x;
                    let to_z = target.position.z - self.base.position.z;
                    let held_yaw = self.yaw;
                    self.yaw = (to_z.atan2(to_x) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
                    let swing = (held_yaw - self.yaw + 90.0) * std::f32::consts::PI / 180.0;
                    self.move_strafing = -util::sin(swing) * self.move_forward;
                    self.move_forward = util::cos(swing) * self.move_forward;
                }
            }

            if dy > 0.0 {
                self.is_jumping = true;
            }
        }

        if let Some(target) = chase {
            self.face_entity(target.position, target.eye_height, 30.0, 30.0);
        }

        if self.base.blocked_horizontally && self.path.is_none() {
            self.is_jumping = true;
        }
        if rand.next_float() < 0.8 && (self.base.in_water || self.in_lava) {
            self.is_jumping = true;
        }
    }

    fn is_inside_opaque_block(&self, world_map: &World) -> bool {
        for corner in 0..8 {
            let index = corner as i32;
            let dx = ((index % 2) as f64 - 0.5) * self.base.width * 0.9;
            let dy = (((index / 2) % 2) as f64 - 0.5) * 0.1;
            let dz = (((index / 4) % 2) as f64 - 0.5) * self.base.width * 0.9;
            let x = util::floor_double(self.base.position.x + dx);
            let y = util::floor_double(self.base.position.y + self.eye_height() + dy);
            let z = util::floor_double(self.base.position.z + dz);
            if world_map.get_block(BlockPos::new(x, y, z)).is_opaque_cube() {
                return true;
            }
        }
        false
    }

    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        if world_map.get_block(pos.offset(0, -1, 0)) == rosebed_block::block::Block::grass {
            return 10.0;
        }
        crate::shims::light::brightness_at(world_map, pos, 0) - 0.5
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        let box_ = self.base.bounding_box();
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(box_.min_y);
        let z = util::floor_double(self.base.position.z);

        if world_map.get_block(BlockPos::new(x, y - 1, z)) != rosebed_block::block::Block::grass {
            return false;
        }
        if world_map
            .get_sky_light(BlockPos::new(x, y, z))
            .max(world_map.get_block_light(BlockPos::new(x, y, z)))
            <= 8
        {
            return false;
        }
        if (self.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        !physics::is_box_obstructed(world_map, box_) && !physics::is_any_liquid(world_map, box_)
    }

    fn update_fire_and_water(&mut self, world_map: &World, rand: &mut JavaRandom) {
        self.base.update_water_state(world_map);
        if self.base.in_water {
            self.fall_distance = 0.0;
            self.fire = 0;
        }

        if self.fire > 0 {
            if self.immune_to_fire {
                self.fire = (self.fire - FIREPROOF_COOLING).max(0);
            } else {
                if self.fire % 20 == 0 {
                    let _ = self.hurt(world_map, BURN_DAMAGE, None, rand, |_, _| {});
                }
                self.fire -= 1;
            }
        }

        self.in_lava = physics::is_in_lava(world_map, self.base.bounding_box());
        if self.in_lava && !self.immune_to_fire {
            let _ = self.hurt(world_map, LAVA_DAMAGE, None, rand, |_, _| {});
            self.fire = LAVA_FIRE_TICKS;
        }

        if self.base.position.y < VOID_FLOOR {
            let _ = self.hurt(world_map, VOID_DAMAGE, None, rand, |_, _| {});
        }
    }

    fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning && !self.immune_to_fire {
            let _ = self.hurt(world_map, BURN_DAMAGE, None, rand, |_, _| {});
        }

        let wet = self.is_wet(world_map);
        if entity::step_fire_contact(&mut self.fire, FIRE_RESISTANCE, burning, wet)
            == entity::FireContact::Sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::FIZZ,
                EXTINGUISH_VOLUME,
                EXTINGUISH_PITCH_BASE + (rand.next_float() - rand.next_float()) * 0.4,
            );
        }
    }

    fn is_wet(&self, world_map: &World) -> bool {
        if self.base.in_water {
            return true;
        }
        world_map.can_block_be_rained_on(BlockPos::new(
            util::floor_double(self.base.position.x),
            util::floor_double(self.base.position.y),
            util::floor_double(self.base.position.z),
        ))
    }

    fn update_breathing(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let eye = self.eye_position();
        if self.is_alive()
            && physics::is_inside_water(world_map, eye.x, eye.y, eye.z)
            && !self.breathes_underwater
        {
            self.air -= 1;
            if self.air == -20 {
                self.air = 0;
                self.drowned = true;
                let _ = self.hurt(world_map, DROWN_DAMAGE, None, rand, |_, _| {});
            }
            self.fire = 0;
            return;
        }
        self.air = MAX_AIR;
    }

    /// First half of `Animal.tick`: timers, damage-over-time and view-angle
    /// bookkeeping. The action state runs between this and [`Self::tick_after_action`].
    pub fn tick_before_action(&mut self, world_map: &World, rand: &mut JavaRandom) {
        self.base.begin_tick();
        self.drowned = false;
        self.last_fall = 0.0;

        let talked = self.living_sound_time;
        self.living_sound_time += 1;
        if rand.next_int_bound(LIVING_SOUND_ROLL) < talked {
            self.living_sound_time = -self.talk_interval;
            self.play_living_sound(world_map, rand);
        }

        self.update_fire_and_water(world_map, rand);

        if self.is_alive() && self.is_inside_opaque_block(world_map) {
            let _ = self.hurt(world_map, SUFFOCATION_DAMAGE, None, rand, |_, _| {});
        }
        self.update_breathing(world_map, rand);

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

        if self.health <= 0 {
            self.is_jumping = false;
            self.move_strafing = 0.0;
            self.move_forward = 0.0;
            self.random_yaw_velocity = 0.0;
            self.clear_path();
        }
    }

    /// Second half of `Animal.tick`: jumping, movement, fire contact and render
    /// yaw. The `after_move` hook is only overridden by `Squid` in the Zig
    /// original, which this crate does not port, so it stays a no-op; the final
    /// `Entity.updateRenderYaw` runs through the real helper in `rosebed-entity`.
    pub fn tick_after_action(&mut self, world_map: &World, rand: &mut JavaRandom) {
        if self.is_jumping {
            if self.base.in_water || self.in_lava {
                self.base.motion.y += LIQUID_PADDLE;
            } else if self.base.on_ground {
                self.base.motion.y = JUMP_VELOCITY;
            }
        }

        self.move_strafing *= 0.98;
        self.move_forward *= 0.98;
        self.random_yaw_velocity *= 0.9;
        self.move_with_heading(world_map, rand);
        self.hurt_in_fire(world_map, rand);
        entity::update_render_yaw(self);
    }

    pub fn to_record(&self) -> entity_nbt::Living {
        entity_nbt::Living {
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

    pub fn restore(&mut self, record: entity_nbt::Living) {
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

impl entity::HasBase for Animal {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }
}

impl entity::RenderYawBody for Animal {
    fn yaw(&self) -> f32 {
        self.yaw
    }

    fn prev_yaw(&self) -> f32 {
        self.prev_yaw
    }

    fn set_prev_yaw(&mut self, value: f32) {
        self.prev_yaw = value;
    }

    fn pitch(&self) -> f32 {
        self.pitch
    }

    fn prev_pitch(&self) -> f32 {
        self.prev_pitch
    }

    fn set_prev_pitch(&mut self, value: f32) {
        self.prev_pitch = value;
    }

    fn render_yaw(&self) -> f32 {
        self.render_yaw
    }

    fn set_render_yaw(&mut self, value: f32) {
        self.render_yaw = value;
    }

    fn prev_render_yaw(&self) -> f32 {
        self.prev_render_yaw
    }

    fn set_prev_render_yaw(&mut self, value: f32) {
        self.prev_render_yaw = value;
    }
}
