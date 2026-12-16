//! Port of `src/game/entity/Animal.zig`.
//!
//! Animal is built on the real workspace ports: `rosebed-block` for the block
//! registry, `rosebed-chunk`/`rosebed-world` for the world, `rosebed-entity`
//! for the base entity, `rosebed-game-physics` for movement and
//! `rosebed-pathfinder` for the A* search. The remaining local adapters are
//! marked `PORT-STUB` with the exact reason they cannot be replaced yet.

use rosebed_block::block::{self, Block};
use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_entity::entity::{self, Entity, HasBase, RemoteBody, RenderYawBody};
use rosebed_entity_nbt::entity_nbt;
use rosebed_game_physics::physics;
use rosebed_item::item::Item;
use rosebed_mobs::mob;
use rosebed_world::world::World;

// ---------------------------------------------------------------------------
// PORT-STUB: `assets` package (`src/assets/root.zig`).
//
// The generated asset table is not part of this repository checkout, so
// `Sound` is the world crate's adapter type (the one `World::play_sound_effect`
// accepts) and only the sounds Animal names are declared. `random.hurt` has no
// definition outside the generated table.
// ---------------------------------------------------------------------------
pub mod assets {
    pub use rosebed_world::assets_shim::Sound;

    pub mod sounds {
        pub mod random {
            use super::super::Sound;

            pub const HURT: Sound = Sound { key: "random/hurt" };
            pub const FIZZ: Sound = rosebed_world::assets_shim::sounds::random::fizz;
        }
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `light` query (`src/world/light.zig`).
//
// `rosebed-light` is the real port, but its `level_at` takes the crate's own
// `light::world::World` container: `rosebed-light` cannot name
// `rosebed_world::World` without a dependency cycle. Only the brightness query
// Animal needs is kept here, over the real World. The world's `brightness`
// field already holds the real `BRIGHTNESS_TABLE`.
// ---------------------------------------------------------------------------
mod light {
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_world::world::World;

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted);
        let level = sky.max(world_map.get_block_light(pos)).max(minimum);
        world_map.brightness[level as usize]
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `pathfinder` (`src/world/pathfinder.zig`).
//
// `rosebed-pathfinder` is the real port, but `to_position`/`to_block` take the
// crate's own `pathfinder::World` shim, whose three-variant `Block` enum has no
// water variant. This bridge copies the animal's `rosebed-world::World` into
// that shim world (solid and liquid blocks both map to `Stone`: neither is
// standable, and clearance only distinguishes them when checking for lava
// below), so the A* search itself is the real one.
// ---------------------------------------------------------------------------
pub mod pathfinding {
    use rosebed_block::block::{Block, Material};
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_pathfinder::pathfinder as pf;
    use rosebed_world::world::World;

    pub use pf::{Mob, Path};

    fn bridge_block(id: Block) -> pf::Block {
        let material = id.material();
        if material == Material::Lava {
            pf::Block::StationaryLava
        } else if material.is_solid() || material.is_liquid() {
            pf::Block::Stone
        } else {
            pf::Block::Air
        }
    }

    fn bridge_world(world_map: &World) -> pf::World {
        let mut bridged = pf::World::init();
        for (coord, chunk) in &world_map.chunks {
            let target = bridged.create_chunk(coord.x, coord.z);
            for x in 0..rosebed_chunk::chunk::WIDTH as u32 {
                for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                    for y in 0..rosebed_chunk::chunk::HEIGHT as u32 {
                        target.set_block(x, y, z, bridge_block(chunk.get_block(x, y, z)));
                    }
                }
            }
        }
        bridged
    }

    pub fn to_position(
        world_map: &World,
        mob: &Mob,
        target_x: f64,
        target_y: f64,
        target_z: f64,
        max_distance: f32,
    ) -> Option<Path> {
        pf::to_position(
            &bridge_world(world_map),
            mob,
            target_x,
            target_y,
            target_z,
            max_distance,
        )
    }

    pub fn to_block(world_map: &World, mob: &Mob, pos: BlockPos, max_distance: f32) -> Option<Path> {
        pf::to_block(&bridge_world(world_map), mob, pos, max_distance)
    }
}

// ---------------------------------------------------------------------------
// Animal.zig proper.
// ---------------------------------------------------------------------------

/// PORT-STUB: the generated `assets` table is absent from this checkout.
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
// Only the "walks the way it is facing" test uses this one directly.
#[cfg_attr(not(test), allow(dead_code))]
const GROUND_ACCELERATION: f32 = 0.1;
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

pub type LivingSoundOf = fn(&mut Animal, &mut JavaRandom) -> Option<assets::Sound>;
pub type PathWeight = fn(&World, BlockPos) -> f32;
pub type ActionState = fn(&mut Animal, &World, Players, &mut JavaRandom);
pub type AfterMove = fn(&mut Animal, &World, &mut JavaRandom);
pub type OnDeath = fn(&mut Animal, &mut JavaRandom);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Movement {
    #[default]
    Walking,
    Flying,
    Drifting,
}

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
    pub living_sound_of: Option<LivingSoundOf>,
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
    pub path: Option<pathfinding::Path>,
    pub killer: Option<Attacker>,
    pub riding: entity::Id,
    pub on_death: OnDeath,
    pub path_weight: PathWeight,
    pub action_state: ActionState,
    pub after_move: AfterMove,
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
    pub living_sound: Option<assets::Sound>,
    pub living_sound_of: Option<LivingSoundOf>,
    pub hurt_sound: Option<assets::Sound>,
    pub death_sound: Option<assets::Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
}

impl Default for Spec {
    fn default() -> Spec {
        Spec {
            width: 0.0,
            height: 0.0,
            max_health: DEFAULT_MAX_HEALTH,
            step_height: DEFAULT_STEP_HEIGHT,
            movement: Movement::Walking,
            immune_to_fire: false,
            breathes_underwater: false,
            takes_fall_damage: true,
            move_speed: DEFAULT_MOVE_SPEED,
            eye_fraction: EYE_HEIGHT_FRACTION,
            living_sound: None,
            living_sound_of: None,
            hurt_sound: Some(DEFAULT_HURT_SOUND),
            death_sound: Some(DEFAULT_HURT_SOUND),
            sound_volume: DEFAULT_SOUND_VOLUME,
            talk_interval: DEFAULT_TALK_INTERVAL,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerView {
    pub id: entity::Id,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<Item>,
    pub name: &'static str,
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
            name: "",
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

#[derive(Clone, Copy, Default, Debug)]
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

    pub fn closest_to(self, position: Vec3, range: f64) -> Option<PlayerView> {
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

    pub fn by_id(self, id: entity::Id) -> Option<PlayerView> {
        for view in self.views {
            if view.id == id {
                return Some(*view);
            }
        }
        None
    }

    pub fn by_name(self, name: &str) -> Option<PlayerView> {
        if name.is_empty() {
            return None;
        }
        for view in self.views {
            if view.name == name {
                return Some(*view);
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub position: Vec3,
    pub eye_height: f64,
    pub ceased: bool,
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
        riding: entity::NO_ID,
        on_death: leave_nothing,
        path_weight: Animal::block_path_weight,
        action_state: update_action_state,
        after_move: settle_nothing,
    }
}

impl Animal {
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
        let sound = match sound {
            Some(sound) => sound,
            None => return,
        };
        world_map.play_sound_effect(self.base.position, sound, self.sound_volume, pitch);
    }

    pub fn play_living_sound(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let name = match self.living_sound_of {
            Some(pick) => pick(self, rand),
            None => self.living_sound,
        };
        let name = match name {
            Some(name) => name,
            None => return,
        };
        self.play_sound(world_map, name, rand);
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

    pub fn clear_path(&mut self) {
        self.path = None;
    }

    pub fn set_path(&mut self, found: Option<pathfinding::Path>) {
        self.clear_path();
        self.path = found;
    }

    pub fn path_towards(&mut self, world_map: &World, target: Vec3, range: f32) {
        let found = pathfinding::to_position(
            world_map,
            &self.path_mob(),
            target.x,
            target.y,
            target.z,
            range,
        );
        self.set_path(found);
    }

    pub fn path_mob(&self) -> pathfinding::Mob {
        let bbox = self.base.bounding_box();
        pathfinding::Mob {
            min_x: bbox.min_x,
            min_y: bbox.min_y,
            min_z: bbox.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
    }

    fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + self.eye_height(),
            self.base.position.z,
        )
    }

    pub fn distance_squared_to(&self, position: Vec3) -> f64 {
        self.base.position.distance_squared_to(position)
    }

    fn is_inside_opaque_block(&self, world_map: &World) -> bool {
        for corner in 0..8 {
            let index: i32 = corner;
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
        if world_map.get_block(pos.offset(0, -1, 0)) == Block::grass {
            return 10.0;
        }
        light::brightness_at(world_map, pos, 0) - 0.5
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        let bbox = self.base.bounding_box();
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(bbox.min_y);
        let z = util::floor_double(self.base.position.z);

        if world_map.get_block(BlockPos::new(x, y - 1, z)) != Block::grass {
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

    fn fall(&mut self, world_map: &World, distance: f32, rand: &mut JavaRandom) {
        if !self.takes_fall_damage {
            return;
        }
        let damage: i32 = (distance - SAFE_FALL_DISTANCE).ceil() as i32;
        if damage <= 0 {
            return;
        }
        self.hurt(world_map, damage, None, rand);
        entity::play_fall_sound(self, world_map);
    }

    fn update_fall_state(&mut self, world_map: &World, dy: f64, rand: &mut JavaRandom) {
        if self.base.on_ground {
            if self.fall_distance > 0.0 {
                self.last_fall = self.fall_distance;
                let distance = self.fall_distance;
                self.fall(world_map, distance, rand);
                self.fall_distance = 0.0;
            }
        } else if dy < 0.0 {
            self.fall_distance -= dy as f32;
        }
    }
}

fn turn_towards(current: f32, target: f32, limit: f32) -> f32 {
    current + entity::wrap_degrees(target - current).clamp(-limit, limit)
}

impl Animal {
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
                AIR_FRICTION,
            )
        } else {
            AIR_FRICTION
        };
        let drag: f64 = if self.base.in_water {
            WATER_DRAG
        } else if self.in_lava {
            LAVA_DRAG
        } else {
            friction as f64
        };

        let swimming = self.base.in_water || self.in_lava;
        let acceleration: f32 = if !swimming && self.base.on_ground {
            physics::walk_acceleration(friction)
        } else {
            AIR_ACCELERATION
        };

        self.move_flying(strafe, forward, acceleration);
        let moved = self.base.r#move(world_map);
        self.update_fall_state(world_map, moved.dy, rand);

        self.base.motion.x *= drag;
        self.base.motion.y *= drag;
        self.base.motion.z *= drag;
    }

    fn drift_with_heading(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let moved = self.base.r#move(world_map);
        self.update_fall_state(world_map, moved.dy, rand);
    }

    fn move_with_heading(
        &mut self,
        world_map: &World,
        strafe: f32,
        forward: f32,
        rand: &mut JavaRandom,
    ) {
        if self.movement == Movement::Drifting {
            self.drift_with_heading(world_map, rand);
            return;
        }

        let was_on_ground = self.base.on_ground;
        let before_y = self.base.position.y;

        if self.movement == Movement::Flying {
            self.fly_with_heading(world_map, strafe, forward, rand);
        } else if self.base.in_water || self.in_lava {
            let drag: f64 = if self.base.in_water {
                WATER_DRAG
            } else {
                LAVA_DRAG
            };
            self.move_flying(strafe, forward, LIQUID_ACCELERATION);
            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);

            self.base.motion.x *= drag;
            self.base.motion.y *= drag;
            self.base.motion.z *= drag;
            self.base.motion.y -= LIQUID_GRAVITY;

            let climb = self.base.motion.y + 0.6 - self.base.position.y + before_y;
            if (moved.blocked_x || moved.blocked_z)
                && self.base.is_offset_position_in_liquid(
                    world_map,
                    self.base.motion.x,
                    climb,
                    self.base.motion.z,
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
                strafe,
                forward,
                if was_on_ground {
                    physics::walk_acceleration(friction)
                } else {
                    AIR_ACCELERATION
                },
            );

            if self.is_on_ladder(world_map) {
                let cap = block::ladder_climb_cap;
                self.base.motion.x = self.base.motion.x.clamp(-cap, cap);
                self.base.motion.z = self.base.motion.z.clamp(-cap, cap);
                self.fall_distance = 0.0;
                self.base.motion.y = self.base.motion.y.max(-cap);
            }

            let moved = self.base.r#move(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            if self.base.blocked_horizontally && self.is_on_ladder(world_map) {
                self.base.motion.y = block::ladder_climb_lift;
            }

            self.base.motion.y -= GRAVITY;
            self.base.motion.y *= VERTICAL_DRAG;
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

        let target_yaw = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
        let target_pitch = -((dy.atan2(flat) * 180.0 / std::f64::consts::PI) as f32);

        self.pitch = -turn_towards(self.pitch, target_pitch, pitch_speed);
        self.yaw = turn_towards(self.yaw, target_yaw, yaw_speed);
    }

    pub fn despawn_check(&mut self, players: Players, rand: &mut JavaRandom) {
        if !self.can_despawn {
            return;
        }
        let view = match players.closest_to(self.base.position, -1.0) {
            Some(view) => view,
            None => return,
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

    pub fn idle_action_state(&mut self, players: Players, rand: &mut JavaRandom) {
        self.entity_age += 1;
        self.despawn_check(players, rand);
        self.move_strafing = 0.0;
        self.move_forward = 0.0;

        if rand.next_float() < 0.02 {
            let nearby = players.closest_to(self.base.position, LOOK_RANGE);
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

        let target = match best {
            Some(target) => target,
            None => return,
        };
        let found = pathfinding::to_block(
            world_map,
            &self.path_mob(),
            BlockPos::new(target[0], target[1], target[2]),
            WANDER_RADIUS,
        );
        self.set_path(found);
    }

    pub fn follow_path(&mut self, rand: &mut JavaRandom, chase: Option<Chase>) {
        let feet_y: f64 = util::floor_double(self.base.bounding_box().min_y + 0.5) as f64;
        let reach = self.base.width * 2.0;

        let mut node: Option<Vec3> = Some(self.path.as_ref().unwrap().position(&self.path_mob()));
        while let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            if dx * dx + dz * dz >= reach * reach {
                break;
            }

            self.path.as_mut().unwrap().increment_index();
            if self.path.as_ref().unwrap().is_finished() {
                node = None;
                self.clear_path();
            } else {
                node = Some(self.path.as_ref().unwrap().position(&self.path_mob()));
            }
        }

        self.is_jumping = false;
        if let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            let dy = position.y - feet_y;

            let target_yaw = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
            self.move_forward = self.move_speed;
            self.yaw += entity::wrap_degrees(target_yaw - self.yaw).clamp(-30.0, 30.0);

            if let Some(target) = chase {
                if target.ceased {
                    let to_x = target.position.x - self.base.position.x;
                    let to_z = target.position.z - self.base.position.z;
                    let held_yaw = self.yaw;
                    self.yaw = ((to_z.atan2(to_x) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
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
                    self.hurt(world_map, BURN_DAMAGE, None, rand);
                }
                self.fire -= 1;
            }
        }

        self.in_lava = physics::is_in_lava(world_map, self.base.bounding_box());
        if self.in_lava && !self.immune_to_fire {
            self.hurt(world_map, LAVA_DAMAGE, None, rand);
            self.fire = LAVA_FIRE_TICKS;
        }

        if self.base.position.y < VOID_FLOOR {
            self.hurt(world_map, VOID_DAMAGE, None, rand);
        }
    }

    fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning && !self.immune_to_fire {
            self.hurt(world_map, BURN_DAMAGE, None, rand);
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
                self.hurt(world_map, DROWN_DAMAGE, None, rand);
            }
            self.fire = 0;
            return;
        }
        self.air = MAX_AIR;
    }

    pub fn tick(&mut self, world_map: &World, players: Players, rand: &mut JavaRandom) {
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
            self.hurt(world_map, SUFFOCATION_DAMAGE, None, rand);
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

        entity::step_remote(self);

        if self.health <= 0 {
            self.is_jumping = false;
            self.move_strafing = 0.0;
            self.move_forward = 0.0;
            self.random_yaw_velocity = 0.0;
            self.clear_path();
        } else if self.base.remote.is_none() {
            let action = self.action_state;
            action(self, world_map, players, rand);
        }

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
        let strafe = self.move_strafing;
        let forward = self.move_forward;
        self.move_with_heading(world_map, strafe, forward, rand);
        self.hurt_in_fire(world_map, rand);
        let after_move = self.after_move;
        after_move(self, world_map, rand);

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
        let progress = (self.death_time as f32 + partial_ticks - 1.0) / 20.0 * 1.6;
        progress.sqrt().min(1.0) * self.death_max_rotation
    }
}

impl HasBase for Animal {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }
}

impl RemoteBody for Animal {
    fn yaw(&self) -> Option<f32> {
        Some(self.yaw)
    }

    fn set_yaw(&mut self, value: f32) {
        self.yaw = value;
    }

    fn pitch(&self) -> Option<f32> {
        Some(self.pitch)
    }

    fn set_pitch(&mut self, value: f32) {
        self.pitch = value;
    }
}

impl RenderYawBody for Animal {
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

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) {
    let wants_new_path = if animal.path.is_none() {
        rand.next_int_bound(80) == 0 || rand.next_int_bound(80) == 0
    } else {
        rand.next_int_bound(80) == 0
    };
    if wants_new_path {
        animal.find_wander_path(world_map, rand);
    }

    animal.pitch = 0.0;

    if animal.path.is_some() && rand.next_int_bound(100) != 0 {
        animal.follow_path(rand, None);
    } else {
        animal.idle_action_state(players, rand);
        animal.clear_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicU32, Ordering};

    use rosebed_chunk::chunk::WIDTH as CHUNK_WIDTH;

    static DEATH_COUNT: AtomicU32 = AtomicU32::new(0);

    fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..CHUNK_WIDTH as u32 {
            for z in 0..CHUNK_WIDTH as u32 {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }

    fn count_deaths(_: &mut Animal, _: &mut JavaRandom) {
        DEATH_COUNT.fetch_add(1, Ordering::SeqCst);
    }

    fn approx(expected: f64, actual: f64, tolerance: f64) {
        assert!(
            (expected - actual).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn approx_f32(expected: f32, actual: f32, tolerance: f32) {
        assert!(
            (expected - actual).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn test_spec() -> Spec {
        Spec {
            width: 0.9,
            height: 0.9,
            ..Spec::default()
        }
    }

    fn test_animal(position: Vec3) -> Animal {
        spawn(position, test_spec())
    }

    fn grass_world() -> World {
        let mut w = World::new();

        let mut chunk_x: i32 = -1;
        while chunk_x <= 1 {
            let mut chunk_z: i32 = -1;
            while chunk_z <= 1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..CHUNK_WIDTH as u32 {
                    for z in 0..CHUNK_WIDTH as u32 {
                        chunk.set_block(x, 0, z, Block::grass);
                        chunk.set_sky_light(x, 1, z, 15);
                    }
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        w
    }

    #[test]
    fn gravity_pulls_a_spawned_animal_down() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 5.0, 8.0));

        animal.tick(&w, Players::default(), &mut rand);
        approx(-0.0784, animal.base.motion.y, 1.0e-9);

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.base.position.y < 5.0);
    }

    #[test]
    fn an_animal_on_grass_eventually_picks_a_path_and_walks_it() {
        let w = grass_world();

        let mut rand = JavaRandom::new(7);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let mut walked = false;
        for _ in 0..400 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.path.is_some() {
                walked = true;
            }
        }

        assert!(walked);
        assert!(animal.base.position.x != 8.5 || animal.base.position.z != 8.5);
    }

    #[test]
    fn a_wandering_animal_walks_along_the_surface_rather_than_sinking_or_floating() {
        let w = grass_world();

        let mut rand = JavaRandom::new(3);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        for _ in 0..200 {
            animal.tick(&w, Players::default(), &mut rand);

            approx(1.0, animal.base.position.y, 1.0e-6);
        }
    }

    #[test]
    fn damage_inside_the_invulnerability_window_only_counts_what_exceeds_the_last_hit() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        assert!(animal.hurt(&w, 3, None, &mut rand));
        assert_eq!(7, animal.health);
        assert_eq!(10, animal.hurt_time);

        assert!(!animal.hurt(&w, 2, None, &mut rand));
        assert_eq!(7, animal.health);

        assert!(animal.hurt(&w, 5, None, &mut rand));
        assert_eq!(5, animal.health);
    }

    #[test]
    fn a_hit_from_a_known_source_knocks_the_animal_away_from_it() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        animal.hurt(
            &w,
            1,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                ..Attacker::default()
            }),
            &mut rand,
        );

        assert!(animal.base.motion.x > 0.0);
        approx(0.4, animal.base.motion.y, 1.0e-9);
    }

    #[test]
    fn the_death_hook_runs_once_on_the_hit_that_empties_the_health_bar() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));
        animal.on_death = count_deaths;
        DEATH_COUNT.store(0, Ordering::SeqCst);

        animal.hurt(&w, 4, None, &mut rand);
        assert_eq!(0, DEATH_COUNT.load(Ordering::SeqCst));

        animal.hurt_resistance = 0;
        animal.hurt(&w, DEFAULT_MAX_HEALTH, None, &mut rand);
        assert_eq!(1, DEATH_COUNT.load(Ordering::SeqCst));

        animal.hurt_resistance = 0;
        animal.hurt(&w, 4, None, &mut rand);
        assert_eq!(1, DEATH_COUNT.load(Ordering::SeqCst));
    }

    #[test]
    fn a_killed_animal_lingers_for_twenty_ticks_before_it_is_removed() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        animal.hurt(&w, animal.max_health, None, &mut rand);
        for _ in 0..DEATH_TICKS {
            animal.tick(&w, Players::default(), &mut rand);
            assert!(!animal.dead);
        }

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.dead);
    }

    #[test]
    fn a_long_fall_hurts_by_the_distance_beyond_three_blocks() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 20.0, 8.5));

        for _ in 0..100 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert!(animal.health < animal.max_health);
        approx_f32(0.0, animal.fall_distance, 1.0e-6);
    }

    #[test]
    fn a_flying_animal_hangs_in_the_air_instead_of_falling_out_of_it() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut flier = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 4.0,
                height: 4.0,
                movement: Movement::Flying,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );

        for _ in 0..200 {
            flier.tick(&w, Players::default(), &mut rand);
        }

        assert!(!flier.base.on_ground);
        approx(60.0, flier.base.position.y, 1.0e-9);
        assert_eq!(flier.max_health, flier.health);
    }

    #[test]
    fn a_flying_animal_keeps_the_push_it_was_given_bleeding_it_off_at_the_air_friction() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut flier = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 0.5,
                height: 0.5,
                movement: Movement::Flying,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );
        flier.base.motion.y = 1.0;

        flier.tick(&w, Players::default(), &mut rand);
        approx(61.0, flier.base.position.y, 1.0e-9);
        approx(AIR_FRICTION as f64, flier.base.motion.y, 1.0e-9);
    }

    #[test]
    fn an_animal_that_takes_no_fall_damage_lands_from_any_height_unhurt() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 0.3,
                height: 0.4,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );

        for _ in 0..300 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert_eq!(animal.max_health, animal.health);
        approx_f32(0.0, animal.fall_distance, 1.0e-6);
    }

    #[test]
    fn a_short_drop_is_walked_off_without_damage() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 3.5, 8.5));

        for _ in 0..60 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert_eq!(animal.max_health, animal.health);
    }

    #[test]
    fn an_animal_held_under_water_drowns_once_its_air_runs_out() {
        let mut w = flat_world(6);

        w.set_block(BlockPos::new(8, 1, 8), Block::stationary_water);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..MAX_AIR {
            animal.tick(&w, Players::default(), &mut rand);
        }
        assert_eq!(animal.max_health, animal.health);
        assert_eq!(0, animal.air);

        for _ in 0..19 {
            animal.tick(&w, Players::default(), &mut rand);
            assert!(!animal.drowned);
        }

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.drowned);
        assert_eq!(animal.max_health - DROWN_DAMAGE, animal.health);

        animal.tick(&w, Players::default(), &mut rand);
        assert!(!animal.drowned);
    }

    #[test]
    fn an_animal_in_open_water_swims_up_and_never_drowns() {
        let mut w = flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..CHUNK_WIDTH as u32 {
                for z in 0..CHUNK_WIDTH as u32 {
                    let mut y: u32 = 1;
                    while y < 6 {
                        chunk.set_block(x, y, z, Block::stationary_water);
                        y += 1;
                    }
                }
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..(MAX_AIR + 100) {
            animal.tick(&w, Players::default(), &mut rand);
        }

        assert_eq!(animal.max_health, animal.health);
        assert!(animal.base.position.y > 4.0);
    }

    #[test]
    fn an_animal_buried_in_stone_suffocates() {
        let w = flat_world(6);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 3.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(animal.max_health - SUFFOCATION_DAMAGE, animal.health);
    }

    #[test]
    fn an_animal_standing_in_lava_catches_fire_and_burns() {
        let mut w = flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..CHUNK_WIDTH as u32 {
                for z in 0..CHUNK_WIDTH as u32 {
                    chunk.set_block(x, 1, z, Block::stationary_lava);
                }
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(animal.max_health - LAVA_DAMAGE, animal.health);
        assert!(animal.fire > 0);
    }

    #[test]
    fn an_animal_in_a_fire_block_is_scorched_and_catches_alight_once_its_resistance_runs_out() {
        let mut w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(-FIRE_RESISTANCE, animal.fire);
        assert_eq!(animal.max_health, animal.health);

        w.set_block(BlockPos::new(8, 1, 8), Block::fire);
        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(entity::CAUGHT_FIRE_TICKS, animal.fire);
        assert_eq!(animal.max_health - BURN_DAMAGE, animal.health);
    }

    #[test]
    fn rain_sizzles_a_burning_animal_out() {
        let mut w = flat_world(1);
        w.weather.raining = true;
        w.weather.rain_strength = 1.0;

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..CHUNK_WIDTH as u32 {
                for z in 0..CHUNK_WIDTH as u32 {
                    chunk.set_climate(x, z, 0.7, 0.8);
                }
            }
        }
        assert!(w.can_block_be_rained_on(BlockPos::new(8, 1, 8)));

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.fire = LAVA_FIRE_TICKS;

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(-FIRE_RESISTANCE, animal.fire);
    }

    #[test]
    fn an_animal_far_from_the_player_despawns() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let far_away = PlayerView {
            position: Vec3::new(8.5, 1.0, 400.0),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        for _ in 0..200 {
            animal.tick(&w, Players::one(&far_away), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(animal.dead);
    }

    #[test]
    fn an_animal_near_the_player_is_kept_alive_however_old_it_gets() {
        let w = grass_world();

        let mut rand = JavaRandom::new(5);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.entity_age = 5000;

        let nearby = PlayerView {
            position: Vec3::new(10.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        for _ in 0..600 {
            animal.tick(&w, Players::one(&nearby), &mut rand);
        }

        assert!(!animal.dead);
    }

    #[test]
    fn an_idle_animal_turns_to_watch_a_player_who_walks_up_to_it() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(2);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let nearby = PlayerView {
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let mut watched = false;
        for _ in 0..300 {
            animal.tick(&w, Players::one(&nearby), &mut rand);
            if animal.watched_player.is_some() {
                watched = true;
            }
        }

        assert!(watched);
    }

    #[test]
    fn an_animal_only_spawns_on_lit_grass() {
        let mut w = grass_world();

        let on_grass = test_animal(Vec3::new(8.5, 1.0, 8.5));
        assert!(on_grass.can_spawn_here(&w));

        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 0, 8, Block::stone);
        assert!(!on_grass.can_spawn_here(&w));

        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 0, 8, Block::grass);
        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 4);
        assert!(!on_grass.can_spawn_here(&w));
    }

    #[test]
    fn a_taller_animal_needs_the_headroom_its_own_height_asks_for() {
        let mut w = grass_world();

        w.set_block(BlockPos::new(8, 2, 8), Block::stone);

        let short = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.9,
                height: 0.9,
                ..Spec::default()
            },
        );
        let tall = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.9,
                height: 1.3,
                ..Spec::default()
            },
        );

        assert!(short.can_spawn_here(&w));
        assert!(!tall.can_spawn_here(&w));
    }

    #[test]
    fn the_death_tilt_rolls_the_corpse_onto_its_side_over_the_death_animation() {
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        approx_f32(0.0, animal.death_tilt(0.0), 1.0e-6);

        animal.death_time = 1;
        assert!(animal.death_tilt(1.0) > 0.0);

        animal.death_time = DEATH_TICKS;
        approx_f32(90.0, animal.death_tilt(1.0), 1.0e-6);
    }

    #[test]
    fn an_animal_walks_the_way_it_is_facing() {
        let mut north = test_animal(Vec3::new(8.0, 1.0, 8.0));
        north.yaw = 0.0;
        north.move_flying(0.0, DEFAULT_MOVE_SPEED, GROUND_ACCELERATION);
        assert!(north.base.motion.z > 0.0);
        approx(0.0, north.base.motion.x, 1.0e-6);

        let mut west = test_animal(Vec3::new(8.0, 1.0, 8.0));
        west.yaw = 90.0;
        west.move_flying(0.0, DEFAULT_MOVE_SPEED, GROUND_ACCELERATION);
        assert!(west.base.motion.x < 0.0);
        approx(0.0, west.base.motion.z, 1.0e-6);
    }

    fn view_at(id: entity::Id, x: f64, z: f64) -> PlayerView {
        PlayerView {
            id,
            position: Vec3::new(x, 1.0, z),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        }
    }

    #[test]
    fn the_closest_player_is_the_nearest_one_inside_the_range_and_none_beyond_it() {
        let views = [
            view_at(1, 20.0, 0.0),
            view_at(2, 4.0, 0.0),
            view_at(3, 9.0, 0.0),
        ];
        let players = Players::of(&views);
        let origin = Vec3::new(0.0, 1.0, 0.0);

        assert_eq!(2, players.closest_to(origin, -1.0).unwrap().id);
        assert_eq!(2, players.closest_to(origin, 10.0).unwrap().id);
        assert!(players.closest_to(origin, 3.0).is_none());

        let far = Vec3::new(18.0, 1.0, 0.0);
        assert_eq!(1, players.closest_to(far, -1.0).unwrap().id);
    }

    #[test]
    fn an_animal_watches_whichever_player_is_nearer_and_forgets_one_that_walks_away() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(2);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let mut views = [view_at(1, 40.5, 8.5), view_at(2, 11.5, 8.5)];

        let mut watched: Option<entity::Id> = None;
        {
            let players = Players::of(&views);
            for _ in 0..300 {
                animal.tick(&w, players, &mut rand);
                if let Some(id) = animal.watched_player {
                    watched = Some(id);
                }
            }
        }
        assert_eq!(2, watched.unwrap());

        views[1] = view_at(2, 400.5, 8.5);
        let players = Players::of(&views);
        for _ in 0..40 {
            animal.tick(&w, players, &mut rand);
        }
        assert!(animal.watched_player.is_none());
    }

    #[test]
    fn an_animal_beside_one_player_is_kept_alive_however_far_the_other_has_wandered() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let views = [view_at(1, 8.5, 900.0), view_at(2, 10.5, 8.5)];
        for _ in 0..200 {
            animal.tick(&w, Players::of(&views), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(!animal.dead);
    }

    #[test]
    fn an_animal_every_player_has_left_behind_despawns() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let views = [view_at(1, 8.5, 900.0), view_at(2, 900.0, 8.5)];
        for _ in 0..200 {
            animal.tick(&w, Players::of(&views), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(animal.dead);
    }

    #[test]
    fn a_landing_records_how_far_it_fell_and_only_for_the_tick_it_lands_on() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 20.0, 8.5));

        let mut landed: f32 = 0.0;
        for _ in 0..200 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.last_fall > 0.0 {
                landed = animal.last_fall;
                break;
            }
        }

        assert!(landed > 3.0);
        assert!(animal.base.on_ground);

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(0.0, animal.last_fall);
    }
}
