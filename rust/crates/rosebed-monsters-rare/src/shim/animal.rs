//! PORT-STUB: minimal local stand-in for `src/game/entity/Animal.zig` (and the
//! `src/game/Entity.zig` base it embeds).
//!
//! The fields, callbacks and the tick/hurt/movement/pathing behaviour the six
//! ported monsters reach are mirrored; render-only helpers, walking-step
//! bookkeeping and remote-entity interpolation are reduced. Paths come from
//! the straight-line pathfinder shim.

use rosebed_core::math::util;
use rosebed_core::math::{Aabb, Vec3};

use crate::shim::assets;
use crate::shim::assets::Sound;
use crate::shim::gpa::Gpa;
use crate::shim::physics;
use crate::shim::world::{self, BlockPos, JavaRandom, World};
use crate::shim::AnyResult;

pub type EntityId = u32;
pub const no_id: EntityId = 0;

#[derive(Clone, Copy, Debug)]
pub struct Remote {
    pub server_x: i32,
    pub server_y: i32,
    pub server_z: i32,
    pub position: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub increments: i32,
}

impl Default for Remote {
    fn default() -> Remote {
        Remote {
            server_x: 0,
            server_y: 0,
            server_z: 0,
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            increments: 0,
        }
    }
}

impl Remote {
    pub const scale: f64 = 32.0;
    pub const increments_per_update: i32 = 3;

    pub fn decode(value: i32) -> f64 {
        value as f64 / Remote::scale
    }

    pub fn at(x: i32, y: i32, z: i32) -> Remote {
        Remote {
            server_x: x,
            server_y: y,
            server_z: z,
            position: Vec3::new(Remote::decode(x), Remote::decode(y), Remote::decode(z)),
            ..Remote::default()
        }
    }
}

/// PORT-STUB: `src/game/Entity.zig`'s embedded state, reduced to the fields
/// the animal code reads.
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
    pub const caught_fire_ticks: i32 = 300;

    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: no_id,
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

    pub fn bounding_box(&self) -> Aabb {
        let half = self.width / 2.0;
        Aabb::new(
            self.position.x - half,
            self.position.y,
            self.position.z - half,
            self.position.x + half,
            self.position.y + self.height,
            self.position.z + half,
        )
    }

    pub fn light_sample_position(&self) -> [i32; 3] {
        [
            util::floor_double(self.position.x),
            util::floor_double(self.position.y + self.height * 0.66),
            util::floor_double(self.position.z),
        ]
    }

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }

    pub fn update_water_state(&mut self, world_map: &World) {
        match physics::handle_water_movement(world_map, self.bounding_box().expand(0.0, -0.4, 0.0)) {
            None => self.in_water = false,
            Some(push) => {
                self.motion = self.motion.add(push);
                self.in_water = true;
            }
        }
    }

    pub fn is_on_ladder(&self, world_map: &World) -> bool {
        let x = util::floor_double(self.position.x);
        let y = util::floor_double(self.bounding_box().min_y);
        let z = util::floor_double(self.position.z);
        world_map.get_block(BlockPos::new(x, y, z)) == world::Block::ladder
    }

    pub fn is_offset_position_in_liquid(&self, world_map: &World, dx: f64, dy: f64, dz: f64) -> bool {
        physics::is_offset_position_in_liquid(world_map, self.bounding_box(), dx, dy, dz)
    }

    pub fn move_entity(&mut self, world_map: &World) -> Moved {
        let before_x = self.position.x;
        let before_z = self.position.z;
        let mut dx = self.motion.x;
        let mut dy = self.motion.y;
        let mut dz = self.motion.z;
        if self.in_web {
            self.in_web = false;
            dx *= world::block::web_drag;
            dy *= world::block::web_vertical_drag;
            dz *= world::block::web_drag;
            self.motion = Vec3::ZERO;
        }

        let sneak_stepping = self.sneaking && self.on_ground;

        self.y_size *= 0.4;
        let result = physics::move_entity_stepping(
            world_map,
            self.bounding_box(),
            dx,
            dy,
            dz,
            self.step_height,
            self.on_ground,
            sneak_stepping,
            self.y_size,
            &[],
        );
        self.y_size = result.y_size;

        self.position = Vec3::new(
            (result.aabb.min_x + result.aabb.max_x) / 2.0,
            result.aabb.min_y,
            (result.aabb.min_z + result.aabb.max_z) / 2.0,
        );

        let moved = Moved {
            dx: result.dx,
            dy: result.dy,
            dz: result.dz,
            blocked_x: dx != result.dx,
            blocked_y: dy != result.dy,
            blocked_z: dz != result.dz,
        };

        self.on_ground = moved.blocked_y && dy < 0.0;
        self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
        if moved.blocked_x {
            self.motion.x = 0.0;
        }
        if moved.blocked_y {
            self.motion.y = 0.0;
        }
        if moved.blocked_z {
            self.motion.z = 0.0;
        }

        // PORT-STUB: step-sound bookkeeping (`trackWalking`) is not shimmed;
        // only the distance counter it would advance is kept.
        if self.triggers_walking && !sneak_stepping {
            let ddx = self.position.x - before_x;
            let ddz = self.position.z - before_z;
            self.distance_walked += ((ddx * ddx + ddz * ddz).sqrt() * 0.6) as f32;
        }

        if physics::touches_block(world_map, self.bounding_box(), world::Block::web) {
            self.in_web = true;
        }

        let mut soul_sand = physics::count_touched_blocks(world_map, self.bounding_box(), world::Block::soul_sand);
        while soul_sand > 0 {
            soul_sand -= 1;
            self.motion.x *= world::block::soul_sand_drag;
            self.motion.z *= world::block::soul_sand_drag;
        }

        moved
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

    pub fn step_fire_contact(fire: &mut i32, resistance: i32, burning: bool, wet: bool) -> FireContact {
        if burning {
            if !wet {
                *fire += 1;
                if *fire == 0 {
                    *fire = Entity::caught_fire_ticks;
                }
            }
        } else if *fire <= 0 {
            *fire = -resistance;
        }

        if wet && *fire > 0 {
            *fire = -resistance;
            return FireContact::sizzled;
        }
        FireContact::none
    }

    pub fn play_fall_sound(_body: &Animal, _world_map: &World) {}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FireContact {
    none,
    sizzled,
}

pub struct Moved {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub blocked_x: bool,
    pub blocked_y: bool,
    pub blocked_z: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Movement {
    walking,
    flying,
    drifting,
}

#[derive(Clone, Copy)]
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
    pub living_sound: Option<Sound>,
    pub living_sound_of: Option<fn(&mut Animal, &mut JavaRandom) -> Option<Sound>>,
    pub hurt_sound: Option<Sound>,
    pub death_sound: Option<Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
}

impl Spec {
    pub const DEFAULT: Spec = Spec {
        width: 0.0,
        height: 0.0,
        max_health: default_max_health,
        step_height: default_step_height,
        movement: Movement::walking,
        immune_to_fire: false,
        breathes_underwater: false,
        takes_fall_damage: true,
        move_speed: default_move_speed,
        eye_fraction: eye_height_fraction,
        living_sound: None,
        living_sound_of: None,
        hurt_sound: Some(assets::sounds::random::hurt),
        death_sound: Some(assets::sounds::random::hurt),
        sound_volume: default_sound_volume,
        talk_interval: default_talk_interval,
    };
}

impl Default for Spec {
    fn default() -> Spec {
        Spec::DEFAULT
    }
}

pub const living_sound_roll: i32 = 1000;
pub const default_sound_volume: f32 = 1.0;
pub const default_talk_interval: i32 = 80;
pub const passive_talk_interval: i32 = 120;
pub const default_max_health: i32 = 10;
pub const default_step_height: f64 = 0.5;
pub const max_air: i32 = 300;
pub const eye_height_fraction: f64 = 0.85;
pub const hurt_resistance_ticks: i32 = 20;
pub const death_ticks: i32 = 20;
pub const default_move_speed: f32 = 0.7;
pub const default_look_pitch_speed: f32 = 40.0;
pub const default_death_max_rotation: f32 = 90.0;
pub const chase_path_range: f32 = 16.0;

const wander_radius: f32 = 10.0;
const gravity: f64 = 0.08;
const vertical_drag: f64 = 0.98;
const air_friction: f32 = 0.91;
const air_acceleration: f32 = 0.02;
const liquid_acceleration: f32 = 0.02;
const water_drag: f64 = 0.8;
const lava_drag: f64 = 0.5;
const liquid_gravity: f64 = 0.02;
const liquid_climb_out: f64 = 0.3;
const liquid_paddle: f64 = 0.04;
const jump_velocity: f64 = 0.42;

const look_range: f64 = 8.0;
const despawn_distance_squared: f64 = 16384.0;
const forget_distance_squared: f64 = 1024.0;
const persistent_age: i32 = 600;

const drown_damage: i32 = 2;
const suffocation_damage: i32 = 1;
const burn_damage: i32 = 1;
const lava_damage: i32 = 4;
const void_damage: i32 = 4;
const lava_fire_ticks: i32 = 600;
const fire_resistance: i32 = 1;
const fireproof_cooling: i32 = 4;
const void_floor: f64 = -64.0;
const extinguish_volume: f32 = 0.7;
const extinguish_pitch_base: f32 = 1.6;
const safe_fall_distance: f32 = 3.0;
const knockback_strength: f64 = 0.4;

#[derive(Clone, Copy, Debug)]
pub struct PlayerView {
    pub id: EntityId,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<world::Item>,
    pub name: &'static str,
}

impl PlayerView {
    pub fn new(position: Vec3, eye_height: f64) -> PlayerView {
        PlayerView {
            id: no_id,
            position,
            eye_height,
            alive: true,
            height: 1.8,
            held: None,
            name: "",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: EntityId,
    pub mob: EntityId,
    pub mob_type: Option<crate::shim::mob::Id>,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: no_id,
            mob: no_id,
            mob_type: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

impl<'a> Players<'a> {
    pub fn of(views: &'a [PlayerView]) -> Players<'a> {
        Players { views }
    }

    pub fn one(view: &'a PlayerView) -> Players<'a> {
        Players { views: std::slice::from_ref(view) }
    }

    pub fn empty() -> Players<'a> {
        Players { views: &[] }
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

    pub fn by_id(&self, id: EntityId) -> Option<PlayerView> {
        self.views.iter().copied().find(|view| view.id == id)
    }

    pub fn by_name(&self, name: &[u8]) -> Option<PlayerView> {
        if name.is_empty() {
            return None;
        }
        self.views
            .iter()
            .copied()
            .find(|view| view.name.as_bytes() == name)
    }
}

impl<'a> Default for Players<'a> {
    fn default() -> Players<'a> {
        Players { views: &[] }
    }
}

pub type OnDeath = fn(&mut Animal, &mut JavaRandom);
pub type PathWeight = fn(&World, BlockPos) -> f32;
pub type ActionState =
    fn(&mut Animal, Gpa, &World, Players<'_>, &mut JavaRandom) -> AnyResult<()>;
pub type AfterMove = fn(&mut Animal, &World, &mut JavaRandom);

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
    pub living_sound: Option<Sound>,
    pub living_sound_of: Option<fn(&mut Animal, &mut JavaRandom) -> Option<Sound>>,
    pub hurt_sound: Option<Sound>,
    pub death_sound: Option<Sound>,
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
    pub watched_player: Option<EntityId>,
    pub path: Option<world::pathfinder::Path>,
    pub killer: Option<Attacker>,
    pub riding: EntityId,
    pub on_death: OnDeath,
    pub path_weight: PathWeight,
    pub action_state: ActionState,
    pub after_move: AfterMove,
}

fn leave_nothing(_: &mut Animal, _: &mut JavaRandom) {}

fn settle_nothing(_: &mut Animal, _: &World, _: &mut JavaRandom) {}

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
        look_pitch_speed: default_look_pitch_speed,
        can_despawn: true,
        climbs_walls: false,
        death_max_rotation: default_death_max_rotation,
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
        air: max_air,
        fire: 0,
        fall_distance: 0.0,
        last_fall: 0.0,
        entity_age: 0,
        living_sound: spec.living_sound,
        living_sound_of: spec.living_sound_of,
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
        riding: no_id,
        on_death: leave_nothing,
        path_weight: block_path_weight,
        action_state: update_action_state,
        after_move: settle_nothing,
    }
}

impl Animal {
    /// Namespace-style access matching Zig's `Animal.spawn`.
    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        crate::shim::animal::spawn(position, spec)
    }

    pub fn play_sound(&self, world_map: &World, sound: Sound, rand: &mut JavaRandom) {
        world_map.play_sound_effect(
            self.base.position,
            sound,
            self.sound_volume,
            (rand.next_float() - rand.next_float()) * 0.2 + 1.0,
        );
    }

    pub fn play_damage_sound(&self, world_map: &World, sound: Option<Sound>, rand: &mut JavaRandom) {
        let pitch = (rand.next_float() - rand.next_float()) * 0.2 + 1.0;
        let Some(sound) = sound else { return };
        world_map.play_sound_effect(self.base.position, sound, self.sound_volume, pitch);
    }

    pub fn play_living_sound(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let name = match self.living_sound_of {
            Some(pick) => pick(self, rand),
            None => self.living_sound,
        };
        let Some(name) = name else { return };
        self.play_sound(world_map, name, rand);
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.clear_path(gpa);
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

    pub fn clear_path(&mut self, gpa: Gpa) {
        if let Some(path) = self.path.as_mut() {
            path.deinit(gpa);
        }
        self.path = None;
    }

    pub fn set_path(&mut self, gpa: Gpa, found: Option<world::pathfinder::Path>) {
        self.clear_path(gpa);
        self.path = found;
    }

    pub fn path_towards(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        target: Vec3,
        range: f32,
    ) -> AnyResult<()> {
        let found = world::pathfinder::to_position(
            gpa,
            world_map,
            self.path_mob(),
            target.x,
            target.y,
            target.z,
            range,
        )?;
        self.set_path(gpa, found);
        Ok(())
    }

    pub fn path_mob(&self) -> world::pathfinder::Mob {
        let bbox = self.base.bounding_box();
        world::pathfinder::Mob {
            min_x: bbox.min_x,
            min_y: bbox.min_y,
            min_z: bbox.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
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

    pub fn is_inside_opaque_block(&self, world_map: &World) -> bool {
        for corner in 0..8i32 {
            let dx = ((corner % 2) as f64 - 0.5) * self.base.width * 0.9;
            let dy = (((corner / 2) % 2) as f64 - 0.5) * 0.1;
            let dz = (((corner / 4) % 2) as f64 - 0.5) * self.base.width * 0.9;
            let x = util::floor_double(self.base.position.x + dx);
            let y = util::floor_double(self.base.position.y + self.eye_height() + dy);
            let z = util::floor_double(self.base.position.z + dz);
            if world_map.get_block(BlockPos::new(x, y, z)).is_opaque_cube() {
                return true;
            }
        }
        false
    }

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

        if self.hurt_resistance > hurt_resistance_ticks / 2 {
            if amount <= self.last_damage {
                return false;
            }
            self.health -= amount - self.last_damage;
            self.last_damage = amount;
            reacts = false;
        } else {
            self.last_damage = amount;
            self.hurt_resistance = hurt_resistance_ticks;
            self.health -= amount;
            self.hurt_time = 10;
        }

        self.attacked_at_yaw = 0.0;
        if reacts {
            match source {
                Some(from) => {
                    let mut dx = from.position.x - self.base.position.x;
                    let mut dz = from.position.z - self.base.position.z;
                    while dx * dx + dz * dz < 1.0e-4 {
                        dx = (rand.next_double() - rand.next_double()) * 0.01;
                        dz = (rand.next_double() - rand.next_double()) * 0.01;
                    }
                    self.attacked_at_yaw =
                        (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - self.yaw;
                    self.knock_back(dx, dz);
                }
                None => {
                    self.attacked_at_yaw = ((rand.next_double() * 2.0) as i32 * 180) as f32;
                }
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
        self.base.motion.x -= dx / distance * knockback_strength;
        self.base.motion.y += knockback_strength;
        self.base.motion.z -= dz / distance * knockback_strength;
        if self.base.motion.y > knockback_strength {
            self.base.motion.y = knockback_strength;
        }
    }

    fn fall(&mut self, world_map: &World, distance: f32, rand: &mut JavaRandom) {
        if !self.takes_fall_damage {
            return;
        }
        let damage = (distance - safe_fall_distance).ceil() as i32;
        if damage <= 0 {
            return;
        }
        self.hurt(world_map, damage, None, rand);
        Entity::play_fall_sound(self, world_map);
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

    fn fly_with_heading(
        &mut self,
        world_map: &World,
        strafe: f32,
        forward: f32,
        rand: &mut JavaRandom,
    ) {
        let friction: f32 = if self.base.on_ground {
            physics::ground_friction(
                world_map,
                self.base.bounding_box(),
                self.base.position.x,
                self.base.position.z,
                air_friction,
            )
        } else {
            air_friction
        };
        let drag: f64 = if self.base.in_water {
            water_drag
        } else if self.in_lava {
            lava_drag
        } else {
            friction as f64
        };

        let swimming = self.base.in_water || self.in_lava;
        let acceleration: f32 = if !swimming && self.base.on_ground {
            physics::walk_acceleration(friction)
        } else {
            air_acceleration
        };

        self.move_flying(strafe, forward, acceleration);
        let moved = self.base.move_entity(world_map);
        self.update_fall_state(world_map, moved.dy, rand);

        self.base.motion.x *= drag;
        self.base.motion.y *= drag;
        self.base.motion.z *= drag;
    }

    fn drift_with_heading(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let moved = self.base.move_entity(world_map);
        self.update_fall_state(world_map, moved.dy, rand);
    }

    fn move_with_heading(
        &mut self,
        world_map: &World,
        strafe: f32,
        forward: f32,
        rand: &mut JavaRandom,
    ) {
        if self.movement == Movement::drifting {
            self.drift_with_heading(world_map, rand);
            return;
        }

        let was_on_ground = self.base.on_ground;
        let before_y = self.base.position.y;

        if self.movement == Movement::flying {
            self.fly_with_heading(world_map, strafe, forward, rand);
        } else if self.base.in_water || self.in_lava {
            let drag: f64 = if self.base.in_water { water_drag } else { lava_drag };
            self.move_flying(strafe, forward, liquid_acceleration);
            let moved = self.base.move_entity(world_map);
            self.update_fall_state(world_map, moved.dy, rand);

            self.base.motion.x *= drag;
            self.base.motion.y *= drag;
            self.base.motion.z *= drag;
            self.base.motion.y -= liquid_gravity;

            let climb = self.base.motion.y + 0.6 - self.base.position.y + before_y;
            if (moved.blocked_x || moved.blocked_z)
                && self.base.is_offset_position_in_liquid(
                    world_map,
                    self.base.motion.x,
                    climb,
                    self.base.motion.z,
                )
            {
                self.base.motion.y = liquid_climb_out;
            }
        } else {
            let friction: f32 = if was_on_ground {
                physics::ground_friction(
                    world_map,
                    self.base.bounding_box(),
                    self.base.position.x,
                    self.base.position.z,
                    air_friction,
                )
            } else {
                air_friction
            };
            self.move_flying(
                strafe,
                forward,
                if was_on_ground {
                    physics::walk_acceleration(friction)
                } else {
                    air_acceleration
                },
            );

            if self.is_on_ladder(world_map) {
                let cap = world::block::ladder_climb_cap;
                self.base.motion.x = self.base.motion.x.clamp(-cap, cap);
                self.base.motion.z = self.base.motion.z.clamp(-cap, cap);
                self.fall_distance = 0.0;
                self.base.motion.y = self.base.motion.y.max(-cap);
            }

            let moved = self.base.move_entity(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            if self.base.blocked_horizontally && self.is_on_ladder(world_map) {
                self.base.motion.y = world::block::ladder_climb_lift;
            }

            self.base.motion.y -= gravity;
            self.base.motion.y *= vertical_drag;
            self.base.motion.x *= friction as f64;
            self.base.motion.z *= friction as f64;
        }

        self.prev_limb_swing_amount = self.limb_swing_amount;
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let mut swing: f32 = ((dx * dx + dz * dz).sqrt() * 4.0) as f32;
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

        self.pitch = -turn_towards(self.pitch, target_pitch, pitch_speed);
        self.yaw = turn_towards(self.yaw, target_yaw, yaw_speed);
    }

    pub fn despawn_check(&mut self, players: Players<'_>, rand: &mut JavaRandom) {
        if !self.can_despawn {
            return;
        }
        let Some(view) = players.closest_to(self.base.position, -1.0) else {
            return;
        };
        let distance_squared = self.distance_squared_to(view.position);

        if distance_squared > despawn_distance_squared {
            self.dead = true;
        }

        if self.entity_age > persistent_age && rand.next_int_bound(800) == 0 {
            if distance_squared < forget_distance_squared {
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
            let nearby = players.closest_to(self.base.position, look_range);
            match nearby {
                Some(view) if view.alive => {
                    self.watched_player = Some(view.id);
                    self.look_ticks_left = 10 + rand.next_int_bound(20);
                }
                _ => {
                    self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
                }
            }
        }

        let watched = match self.watched_player {
            Some(id) => players.by_id(id),
            None => None,
        };
        match watched {
            Some(view) => {
                self.face_entity(view.position, view.eye_height, 10.0, self.look_pitch_speed);
                self.look_ticks_left -= 1;
                if self.look_ticks_left < 0
                    || !view.alive
                    || self.distance_squared_to(view.position) > look_range * look_range
                {
                    self.watched_player = None;
                }
            }
            None => {
                self.watched_player = None;
                if rand.next_float() < 0.05 {
                    self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
                }
                self.yaw += self.random_yaw_velocity;
                self.pitch = 0.0;
            }
        }

        if self.base.in_water || self.in_lava {
            self.is_jumping = rand.next_float() < 0.8;
        }
    }

    pub fn find_wander_path(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        let mut best_weight: f32 = -99999.0;
        let mut best: Option<[i32; 3]> = None;

        for _ in 0..10 {
            let x = util::floor_double(
                self.base.position.x + rand.next_int_bound(13) as f64 - 6.0,
            );
            let y = util::floor_double(
                self.base.position.y + rand.next_int_bound(7) as f64 - 3.0,
            );
            let z = util::floor_double(
                self.base.position.z + rand.next_int_bound(13) as f64 - 6.0,
            );
            let weight = (self.path_weight)(world_map, BlockPos::new(x, y, z));
            if weight > best_weight {
                best_weight = weight;
                best = Some([x, y, z]);
            }
        }

        let Some(target) = best else { return Ok(()) };
        let found = world::pathfinder::to_block(
            gpa,
            world_map,
            self.path_mob(),
            BlockPos::new(target[0], target[1], target[2]),
            wander_radius,
        )?;
        self.set_path(gpa, found);
        Ok(())
    }

    pub fn follow_path(&mut self, gpa: Gpa, rand: &mut JavaRandom, chase: Option<Chase>) {
        let feet_y: f64 = util::floor_double(self.base.bounding_box().min_y + 0.5) as f64;
        let reach = self.base.width * 2.0;

        let mut node: Option<Vec3> =
            self.path.as_ref().map(|path| path.position(self.path_mob()));
        while let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            if dx * dx + dz * dz >= reach * reach {
                break;
            }

            self.path.as_mut().unwrap().increment_index();
            if self.path.as_ref().unwrap().is_finished() {
                node = None;
                self.clear_path(gpa);
            } else {
                node = self.path.as_ref().map(|path| path.position(self.path_mob()));
            }
        }

        self.is_jumping = false;
        if let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            let dy = position.y - feet_y;

            let target_yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
            self.move_forward = self.move_speed;
            self.yaw += Entity::wrap_degrees(target_yaw - self.yaw).clamp(-30.0, 30.0);

            if let Some(target) = chase {
                if target.ceased {
                    let to_x = target.position.x - self.base.position.x;
                    let to_z = target.position.z - self.base.position.z;
                    let held_yaw = self.yaw;
                    self.yaw = (to_z.atan2(to_x) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
                    let swing =
                        (held_yaw - self.yaw + 90.0) * std::f32::consts::PI / 180.0;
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

    fn update_fire_and_water(&mut self, world_map: &World, rand: &mut JavaRandom) {
        self.base.update_water_state(world_map);
        if self.base.in_water {
            self.fall_distance = 0.0;
            self.fire = 0;
        }

        if self.fire > 0 {
            if self.immune_to_fire {
                self.fire = (self.fire - fireproof_cooling).max(0);
            } else {
                if self.fire % 20 == 0 {
                    self.hurt(world_map, burn_damage, None, rand);
                }
                self.fire -= 1;
            }
        }

        self.in_lava = physics::is_in_lava(world_map, self.base.bounding_box());
        if self.in_lava && !self.immune_to_fire {
            self.hurt(world_map, lava_damage, None, rand);
            self.fire = lava_fire_ticks;
        }

        if self.base.position.y < void_floor {
            self.hurt(world_map, void_damage, None, rand);
        }
    }

    fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning && !self.immune_to_fire {
            self.hurt(world_map, burn_damage, None, rand);
        }

        let wet = self.is_wet(world_map);
        if Entity::step_fire_contact(&mut self.fire, fire_resistance, burning, wet)
            == FireContact::sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::fizz,
                extinguish_volume,
                extinguish_pitch_base + (rand.next_float() - rand.next_float()) * 0.4,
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
                self.hurt(world_map, drown_damage, None, rand);
            }
            self.fire = 0;
            return;
        }
        self.air = max_air;
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.base.begin_tick();
        self.drowned = false;
        self.last_fall = 0.0;

        let talked = self.living_sound_time;
        self.living_sound_time += 1;
        if rand.next_int_bound(living_sound_roll) < talked {
            self.living_sound_time = -self.talk_interval;
            self.play_living_sound(world_map, rand);
        }

        self.update_fire_and_water(world_map, rand);

        if self.is_alive() && self.is_inside_opaque_block(world_map) {
            self.hurt(world_map, suffocation_damage, None, rand);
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
            if self.death_time > death_ticks {
                self.dead = true;
            }
        }

        self.prev_render_yaw = self.render_yaw;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;

        // Entity.stepRemote: only matters for entities driven by the network.

        if self.health <= 0 {
            self.is_jumping = false;
            self.move_strafing = 0.0;
            self.move_forward = 0.0;
            self.random_yaw_velocity = 0.0;
            self.clear_path(gpa);
        } else if self.base.remote.is_none() {
            let action_state = self.action_state;
            action_state(self, gpa, world_map, players, rand)?;
        }

        if self.is_jumping {
            if self.base.in_water || self.in_lava {
                self.base.motion.y += liquid_paddle;
            } else if self.base.on_ground {
                self.base.motion.y = jump_velocity;
            }
        }

        self.move_strafing *= 0.98;
        self.move_forward *= 0.98;
        self.random_yaw_velocity *= 0.9;
        self.move_with_heading(world_map, self.move_strafing, self.move_forward, rand);
        self.hurt_in_fire(world_map, rand);
        let after_move = self.after_move;
        after_move(self, world_map, rand);

        self.update_render_yaw();
        Ok(())
    }

    fn update_render_yaw(&mut self) {
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let travelled: f32 = (dx * dx + dz * dz).sqrt() as f32;

        let mut facing = self.render_yaw;
        if travelled > 0.05 {
            facing = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
        }

        self.render_yaw += Entity::wrap_degrees(facing - self.render_yaw) * 0.3;

        let mut offset = Entity::wrap_degrees(self.yaw - self.render_yaw);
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

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_render_yaw + (self.render_yaw - self.prev_render_yaw) * partial_ticks
    }

    pub fn head_yaw(&self, partial_ticks: f32) -> f32 {
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks;
        yaw - self.render_yaw(partial_ticks)
    }

    pub fn head_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }

    pub fn limb_swing_amount(&self, partial_ticks: f32) -> f32 {
        let amount = self.prev_limb_swing_amount
            + (self.limb_swing_amount - self.prev_limb_swing_amount) * partial_ticks;
        amount.min(1.0)
    }

    pub fn limb_swing_phase(&self, partial_ticks: f32) -> f32 {
        self.limb_swing - self.limb_swing_amount * (1.0 - partial_ticks)
    }

    pub fn death_tilt(&self, partial_ticks: f32) -> f32 {
        if self.death_time == 0 {
            return 0.0;
        }
        let progress =
            (self.death_time as f32 + partial_ticks - 1.0) / 20.0 * 1.6;
        progress.sqrt().min(1.0) * self.death_max_rotation
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        let bbox = self.base.bounding_box();
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(bbox.min_y);
        let z = util::floor_double(self.base.position.z);

        if world_map.get_block(BlockPos::new(x, y - 1, z)) != world::Block::grass {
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

        !physics::is_box_obstructed(world_map, bbox) && !physics::is_any_liquid(world_map, bbox)
    }
}

pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
    if world_map.get_block(pos.offset(0, -1, 0)) == world::Block::grass {
        return 10.0;
    }
    world::light::brightness_at(world_map, pos, 0) - 0.5
}

fn update_action_state(
    self_: &mut Animal,
    gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    let wants_new_path = if self_.path.is_none() {
        rand.next_int_bound(80) == 0 || rand.next_int_bound(80) == 0
    } else {
        rand.next_int_bound(80) == 0
    };
    if wants_new_path {
        self_.find_wander_path(gpa, world_map, rand)?;
    }

    self_.pitch = 0.0;

    if self_.path.is_some() && rand.next_int_bound(100) != 0 {
        self_.follow_path(gpa, rand, None);
    } else {
        self_.idle_action_state(players, rand);
        self_.clear_path(gpa);
    }
    Ok(())
}

fn turn_towards(current: f32, target: f32, limit: f32) -> f32 {
    current + Entity::wrap_degrees(target - current).clamp(-limit, limit)
}

#[derive(Clone, Copy)]
pub struct Chase {
    pub position: Vec3,
    pub eye_height: f64,
    pub ceased: bool,
}
