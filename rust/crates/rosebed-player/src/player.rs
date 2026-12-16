//! Port of `src/game/Player.zig`.
//!
//! The player is an `Entity` plus the game-specific state: view angles,
//! health, inventory, sleeping, portals, fire/air bookkeeping and the camera
//! matrices the renderer asks for.
//!
//! Ownership adaptations from Zig: `self: *Player` receivers become
//! `&mut self`, value receivers `&self`, and the module-level constants keep
//! their values but use Rust's `UPPER_SNAKE_CASE` names. Everything else
//! mirrors the original operation for operation.

use rosebed_core::math::util;
use rosebed_core::math::{Mat4, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::entity_ext::{EntityExt, play_fall_sound};
use crate::shims::achievements::{self, AchievementSet};
use crate::shims::assets;
use crate::shims::block_update;
use crate::shims::physics;
use crate::shims::raycast;
use crate::shims::world::{self, Dimension, World};
use rosebed_block::block::{self, Material};
use rosebed_entity::entity::{self, Entity, FireContact, HasBase, RemoteBody, RenderYawBody};
use rosebed_inventory::inventory::Inventory;

pub const MAX_NAME: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub bytes: [u8; MAX_NAME],
    pub len: usize,
}

impl Default for Name {
    fn default() -> Name {
        Name {
            bytes: [0; MAX_NAME],
            len: 0,
        }
    }
}

impl Name {
    pub fn set(&mut self, value: &[u8]) {
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }

    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    pub fn eql(&self, other: &[u8]) -> bool {
        self.text() == other
    }
}

pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const EYE_HEIGHT: f64 = 1.62;

pub const TURN_SCALE: f32 = 0.15;

const GRAVITY: f64 = 0.08;
const VERTICAL_DRAG: f64 = 0.98;
const AIR_FRICTION: f32 = 0.91;
const AIR_SPEED: f64 = 0.02;
const JUMP_VELOCITY: f64 = 0.42;

const LIQUID_SPEED: f64 = 0.02;
const WATER_DRAG: f64 = 0.8;
const LAVA_DRAG: f64 = 0.5;
const LIQUID_GRAVITY: f64 = 0.02;
const LIQUID_JUMP: f64 = 0.04;
const LIQUID_CLIMB_OUT: f64 = 0.3;

const FLY_SPEED: f64 = 0.05;
const FLY_LIFT: f64 = 0.15;
const FLY_VERTICAL_DRAG: f64 = 0.6;

pub const MAX_AIR: i32 = 300;
pub const MAX_HEALTH: i32 = 20;
pub const PEACEFUL_HEAL_PERIOD: i32 = 20;
pub const PORTAL_COOLDOWN: i32 = 20;
pub const PORTAL_REENTRY_COOLDOWN: i32 = 10;
const PORTAL_FADE_IN: f32 = 0.0125;
const PORTAL_FADE_OUT: f32 = 0.05;
const DROWN_DAMAGE: i32 = 2;
const CACTUS_DAMAGE: i32 = 1;
const BURN_DAMAGE: i32 = 1;
const LAVA_DAMAGE: i32 = 4;
const VOID_DAMAGE: i32 = 4;
const VOID_FLOOR: f64 = -64.0;
const LAVA_FIRE_TICKS: i32 = 600;
const FIRE_RESISTANCE: i32 = 20;
const EXTINGUISH_VOLUME: f32 = 0.7;
const EXTINGUISH_PITCH_BASE: f32 = 1.6;
const HURT_RESISTANCE_TICKS: i32 = 20;
const HURT_ANIMATION_TICKS: i32 = 10;
const HURT_SOUND_VOLUME: f32 = 1.0;
const KNOCKBACK_STRENGTH: f64 = 0.4;

pub const SAFE_FALL_DISTANCE: f32 = 3.0;
const RECORDED_FALL_DISTANCE: f32 = 2.0;

const SNEAK_INPUT_SCALE: f32 = 0.3;
const SNEAK_CAMERA_DIP: f64 = 0.2;

pub const STEP_HEIGHT: f64 = 0.5;
pub const RIDER_Y_OFFSET: f64 = -0.5;

pub const SLEEP_SIZE: f64 = 0.2;
pub const SLEEP_EYE_HEIGHT: f64 = 0.2;
pub const BED_PILLOW_HEIGHT: f64 = 15.0 / 16.0;
pub const BED_CAMERA_HEIGHT: f64 = 0.54;
pub const SLEEP_FADE_TICKS: i32 = 100;
pub const SLEEP_WAKE_TICKS: i32 = 110;
const BED_BODY_REACH: f32 = 1.8;
const BED_REACH_X: f64 = 3.0;
const BED_REACH_Y: f64 = 2.0;
const WAKE_STAND_LIFT: f64 = 0.1;

pub const RIDE_PUSH_SPEED: f64 = AIR_SPEED;

pub struct Player {
    pub base: Entity,
    pub riding: entity::Id,
    pub ride_input: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub prev_limb_swing_amount: f32,
    pub health: i32,
    pub name: Name,
    pub prev_health: i32,
    pub spawn_point: Option<[i32; 3]>,
    pub sleeping: bool,
    pub sleep_timer: i32,
    pub bed: Option<[i32; 3]>,
    pub bed_offset: [f32; 2],
    pub wake_pending: bool,
    pub hurt_time: i32,
    pub max_hurt_time: i32,
    pub attacked_at_yaw: f32,
    pub death_time: i32,
    pub hurt_rand: JavaRandom,
    pub air: i32,
    pub in_portal: bool,
    pub time_in_portal: f32,
    pub prev_time_in_portal: f32,
    pub time_until_portal: i32,
    pub inventory: Inventory,
    pub camera_yaw: f32,
    pub swing_progress: f32,
    pub prev_swing_progress: f32,
    pub swing_ticks: i32,
    pub is_swinging: bool,
    pub prev_camera_yaw: f32,
    pub camera_pitch: f32,
    pub prev_camera_pitch: f32,
    pub jumped: bool,
    pub flying: bool,
    pub drowned: bool,
    pub fire: i32,
    pub in_lava: bool,
    pub hurt_resistance: i32,
    pub last_damage: i32,
    pub damage_taken: i32,
    pub damage_remainder: i32,
    pub fall_distance: f32,
    pub distance_fallen: f32,
    pub earned: AchievementSet,
    pub minecart_start: Option<[i32; 3]>,
    pub y_size: f64,
    pub prev_y_size: f64,
    pub ticks_existed: i32,
}

impl Player {
    pub fn earn(&mut self, id: achievements::Id) {
        self.earned.insert(id);
    }

    pub fn take_earned(&mut self) -> AchievementSet {
        let claimed = self.earned;
        self.earned = AchievementSet::EMPTY;
        claimed
    }

    pub fn spawn(position: Vec3) -> Player {
        let mut player = Player {
            base: Entity::init(position, WIDTH, HEIGHT),
            riding: entity::NO_ID,
            ride_input: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            limb_swing: 0.0,
            limb_swing_amount: 0.0,
            prev_limb_swing_amount: 0.0,
            health: 20,
            name: Name::default(),
            prev_health: 20,
            spawn_point: None,
            sleeping: false,
            sleep_timer: 0,
            bed: None,
            bed_offset: [0.0, 0.0],
            wake_pending: false,
            hurt_time: 0,
            max_hurt_time: 0,
            attacked_at_yaw: 0.0,
            death_time: 0,
            hurt_rand: JavaRandom::new(0),
            air: MAX_AIR,
            in_portal: false,
            time_in_portal: 0.0,
            prev_time_in_portal: 0.0,
            time_until_portal: PORTAL_COOLDOWN,
            inventory: Inventory::default(),
            camera_yaw: 0.0,
            swing_progress: 0.0,
            prev_swing_progress: 0.0,
            swing_ticks: 0,
            is_swinging: false,
            prev_camera_yaw: 0.0,
            camera_pitch: 0.0,
            prev_camera_pitch: 0.0,
            jumped: false,
            flying: false,
            drowned: false,
            fire: 0,
            in_lava: false,
            hurt_resistance: 0,
            last_damage: 0,
            damage_taken: 0,
            damage_remainder: 0,
            fall_distance: 0.0,
            distance_fallen: 0.0,
            earned: AchievementSet::EMPTY,
            minecart_start: None,
            y_size: 0.0,
            prev_y_size: 0.0,
            ticks_existed: 0,
        };
        player.base.step_height = STEP_HEIGHT;
        player
    }

    pub fn tick_ridden(&mut self, world_map: &World, strafe: f32, forward: f32) {
        self.base.begin_tick();
        self.jumped = false;
        self.drowned = false;
        self.base.prev_distance_walked = self.base.distance_walked;
        self.prev_camera_yaw = self.camera_yaw;
        self.prev_camera_pitch = self.camera_pitch;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.prev_render_yaw = self.render_yaw;
        self.prev_y_size = self.y_size;

        self.base.motion = Vec3::ZERO;
        self.fall_distance = 0.0;
        self.base.on_ground = true;

        let dir = self.move_direction(strafe, forward);
        self.ride_input = Vec3::new(
            dir[0] as f64 * RIDE_PUSH_SPEED,
            0.0,
            dir[2] as f64 * RIDE_PUSH_SPEED,
        );

        self.base.update_water_state_in(world_map);
        self.update_fire(world_map);
        self.hurt_in_void(world_map);
        self.update_air(world_map);

        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }
        if self.health <= 0 {
            self.death_time += 1;
        }
    }

    pub fn tick(
        &mut self,
        world_map: &World,
        strafe_in: f32,
        forward_in: f32,
        jump: bool,
        sneak: bool,
    ) {
        self.base.begin_tick();
        self.jumped = false;
        self.drowned = false;
        self.base.prev_distance_walked = self.base.distance_walked;
        self.prev_camera_yaw = self.camera_yaw;
        self.prev_camera_pitch = self.camera_pitch;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.prev_render_yaw = self.render_yaw;

        self.base.sneaking = sneak;
        self.prev_y_size = self.y_size;
        self.y_size *= 0.4;
        if sneak && self.y_size < SNEAK_CAMERA_DIP {
            self.y_size = SNEAK_CAMERA_DIP;
        }

        let mut strafe = strafe_in;
        let mut forward = forward_in;
        if sneak {
            strafe *= SNEAK_INPUT_SCALE;
            forward *= SNEAK_INPUT_SCALE;
        }

        self.base.update_water_state_in(world_map);
        if self.base.in_water {
            self.fall_distance = 0.0;
            self.fire = 0;
        }
        self.update_fire(world_map);
        self.hurt_in_void(world_map);
        self.update_air(world_map);
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }
        if self.health <= 0 {
            self.death_time += 1;
        }

        if self.flying {
            self.fall_distance = 0.0;
            if jump {
                self.base.motion.y += FLY_LIFT;
            }
            if sneak {
                self.base.motion.y -= FLY_LIFT;
            }
        } else if self.base.in_water || self.in_lava {
            if jump {
                self.base.motion.y += LIQUID_JUMP;
            }
        } else if self.base.on_ground && jump {
            self.base.motion.y = JUMP_VELOCITY;
            self.jumped = true;
        }

        let friction: f32 = if self.base.on_ground && !self.flying {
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
        let speed: f64 = if self.flying {
            FLY_SPEED
        } else if self.base.in_water || self.in_lava {
            LIQUID_SPEED
        } else if self.base.on_ground {
            physics::walk_acceleration(friction) as f64
        } else {
            AIR_SPEED
        };
        let dir = self.move_direction(strafe, forward);
        self.base.motion.x += dir[0] as f64 * speed;
        self.base.motion.z += dir[2] as f64 * speed;

        if self.base.is_on_ladder_in(world_map) {
            let cap = block::ladder_climb_cap;
            self.base.motion.x = self.base.motion.x.clamp(-cap, cap);
            self.base.motion.z = self.base.motion.z.clamp(-cap, cap);
            self.fall_distance = 0.0;
            self.base.motion.y = self.base.motion.y.max(-cap);
            if sneak && self.base.motion.y < 0.0 {
                self.base.motion.y = 0.0;
            }
        }

        let before_y = self.base.position.y;
        let moved = self.base.player_move(world_map);
        self.update_fall_state(world_map, moved.dy);
        if self.base.blocked_horizontally && self.base.is_on_ladder_in(world_map) {
            self.base.motion.y = block::ladder_climb_lift;
        }
        self.hurt_on_cactus(world_map);
        self.hurt_in_fire(world_map);

        if self.flying {
            self.base.motion.x *= friction as f64;
            self.base.motion.y *= FLY_VERTICAL_DRAG;
            self.base.motion.z *= friction as f64;
        } else if self.base.in_water || self.in_lava {
            let drag: f64 = if self.base.in_water {
                WATER_DRAG
            } else {
                LAVA_DRAG
            };
            self.base.motion.x *= drag;
            self.base.motion.y *= drag;
            self.base.motion.z *= drag;
            self.base.motion.y -= LIQUID_GRAVITY;

            let blocked_horizontally = moved.blocked_x || moved.blocked_z;
            let step_up = self.base.motion.y + 0.6 - self.base.position.y + before_y;
            if blocked_horizontally
                && self.base.is_offset_position_in_liquid_in(
                    world_map,
                    self.base.motion.x,
                    step_up,
                    self.base.motion.z,
                )
            {
                self.base.motion.y = LIQUID_CLIMB_OUT;
            }
        } else {
            self.base.motion.y -= GRAVITY;
            self.base.motion.y *= VERTICAL_DRAG;
            self.base.motion.x *= friction as f64;
            self.base.motion.z *= friction as f64;
        }

        let mut swing: f32 = (self.base.motion.x * self.base.motion.x
            + self.base.motion.z * self.base.motion.z)
            .sqrt() as f32;
        let mut dip: f32 = ((-self.base.motion.y * 0.2).atan() * 15.0) as f32;
        if swing > 0.1 {
            swing = 0.1;
        }
        if !self.base.on_ground {
            swing = 0.0;
        }
        if self.base.on_ground {
            dip = 0.0;
        }
        self.camera_yaw += (swing - self.camera_yaw) * 0.4;
        self.camera_pitch += (dip - self.camera_pitch) * 0.8;

        self.update_limb_swing();
        entity::update_render_yaw(self);
    }

    pub fn tick_environment(&mut self, world_map: &World, dy: f64) {
        self.ticks_existed = self.ticks_existed.wrapping_add(1);
        if world_map.difficulty == world::Difficulty::Peaceful
            && self.health < MAX_HEALTH
            && self.ticks_existed % PEACEFUL_HEAL_PERIOD == 0
        {
            self.heal(1);
        }

        self.drowned = false;
        self.base.in_water = physics::is_box_in_material(
            world_map,
            self.base.bounding_box().expand(0.0, -0.4, 0.0),
            Material::Water,
        );
        self.update_fire(world_map);
        self.hurt_in_void(world_map);
        self.update_air(world_map);
        self.update_fall_state(world_map, dy);
        self.hurt_on_cactus(world_map);
        self.hurt_in_fire(world_map);
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }
    }

    pub fn tick_remote(&mut self) {
        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.prev_render_yaw = self.render_yaw;

        entity::step_remote(self);

        entity::update_render_yaw(self);
        self.update_limb_swing();
        self.tick_swing();
    }

    fn update_limb_swing(&mut self) {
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

    pub fn is_submerged(&self, world_map: &World) -> bool {
        let eye = self.eye_position();
        physics::is_inside_water(world_map, eye.x, eye.y, eye.z)
    }

    pub fn is_eye_in_lava(&self, world_map: &World) -> bool {
        let eye = self.eye_position();
        physics::is_inside_material(world_map, Material::Lava, eye.x, eye.y, eye.z)
    }

    fn update_fire(&mut self, world_map: &World) {
        if self.base.in_water {
            self.fire = 0;
        }

        if self.fire > 0 {
            if self.fire % 20 == 0 {
                self.hurt(world_map, BURN_DAMAGE);
            }
            self.fire -= 1;
        }

        self.in_lava = physics::is_in_lava(world_map, self.base.bounding_box());
        if self.in_lava {
            self.hurt(world_map, LAVA_DAMAGE);
            self.fire = LAVA_FIRE_TICKS;
        }
    }

    fn hurt_in_fire(&mut self, world_map: &World) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning {
            self.hurt(world_map, BURN_DAMAGE);
        }

        let wet = self.is_wet(world_map);
        if entity::step_fire_contact(&mut self.fire, FIRE_RESISTANCE, burning, wet)
            == FireContact::Sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::FIZZ,
                EXTINGUISH_VOLUME,
                EXTINGUISH_PITCH_BASE
                    + (self.hurt_rand.next_float() - self.hurt_rand.next_float()) * 0.4,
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

    fn hurt_on_cactus(&mut self, world_map: &World) {
        if physics::touches_block(world_map, self.base.bounding_box(), block::Block::cactus) {
            self.hurt(world_map, CACTUS_DAMAGE);
        }
    }

    fn hurt_in_void(&mut self, world_map: &World) {
        if self.base.position.y < VOID_FLOOR {
            self.hurt(world_map, VOID_DAMAGE);
        }
    }

    fn update_air(&mut self, world_map: &World) {
        if self.health > 0 && self.is_submerged(world_map) {
            self.air -= 1;
            if self.air == -20 {
                self.air = 0;
                self.drowned = true;
                self.hurt(world_map, DROWN_DAMAGE);
            }
            self.fire = 0;
            return;
        }
        self.air = MAX_AIR;
    }

    fn fall(&mut self, world_map: &World, distance: f32) {
        if distance >= RECORDED_FALL_DISTANCE {
            self.distance_fallen += distance;
        }

        let damage: i32 = (distance - SAFE_FALL_DISTANCE).ceil() as i32;
        if damage <= 0 {
            return;
        }
        self.hurt(world_map, damage);
        play_fall_sound(self, world_map);
    }

    fn update_fall_state(&mut self, world_map: &World, dy: f64) {
        if self.base.on_ground {
            if self.fall_distance > 0.0 {
                self.fall(world_map, self.fall_distance);
                self.fall_distance = 0.0;
            }
        } else if dy < 0.0 {
            self.fall_distance -= dy as f32;
        }
    }

    pub fn absorbs_hit(&self, amount: i32) -> bool {
        if self.health <= 0 || amount == 0 {
            return true;
        }
        self.hurt_resistance > HURT_RESISTANCE_TICKS / 2 && amount <= self.last_damage
    }

    pub fn hurt(&mut self, world_map: &World, amount: i32) {
        self.damage_from(world_map, amount, None);
    }

    pub fn tp(&mut self, pos: Vec3) {
        self.base.position = pos;
    }

    pub fn hurt_from(&mut self, world_map: &World, amount: i32, source: Vec3) {
        self.damage_from(world_map, amount, Some(source));
    }

    pub fn hurt_by_hostile(&mut self, world_map: &World, amount: i32, source: Option<Vec3>) {
        self.damage_from(
            world_map,
            world_map.difficulty.scale_hostile_damage(amount),
            source,
        );
    }

    fn damage_from(&mut self, world_map: &World, amount: i32, source: Option<Vec3>) {
        if world_map.remote {
            return;
        }
        if self.health <= 0 || amount == 0 {
            return;
        }
        if self.sleeping {
            self.wake_pending = true;
        }
        self.damage_taken += amount;

        if self.hurt_resistance > HURT_RESISTANCE_TICKS / 2 {
            if amount <= self.last_damage {
                return;
            }
            self.apply_damage(amount - self.last_damage);
            self.last_damage = amount;
            self.attacked_at_yaw = 0.0;
            return;
        }

        self.last_damage = amount;
        self.prev_health = self.health;
        self.hurt_resistance = HURT_RESISTANCE_TICKS;
        self.apply_damage(amount);
        self.hurt_time = HURT_ANIMATION_TICKS;
        self.max_hurt_time = HURT_ANIMATION_TICKS;

        if let Some(from) = source {
            let mut dx = from.x - self.base.position.x;
            let mut dz = from.z - self.base.position.z;
            while dx * dx + dz * dz < 1.0e-4 {
                dx = (self.hurt_rand.next_double() - self.hurt_rand.next_double()) * 0.01;
                dz = (self.hurt_rand.next_double() - self.hurt_rand.next_double()) * 0.01;
            }
            self.attacked_at_yaw =
                ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - self.yaw;
            self.knock_back(dx, dz);
        } else {
            self.attacked_at_yaw = ((self.hurt_rand.next_double() * 2.0) as i32 * 180) as f32;
        }

        self.play_hurt_sound(world_map);
    }

    pub fn play_hurt_sound(&mut self, world_map: &World) {
        world_map.play_sound_effect(
            self.base.position,
            assets::sounds::random::HURT,
            HURT_SOUND_VOLUME,
            (self.hurt_rand.next_float() - self.hurt_rand.next_float()) * 0.2 + 1.0,
        );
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

    fn apply_damage(&mut self, amount: i32) {
        let scaled = amount * (25 - self.inventory.total_armor_value()) + self.damage_remainder;
        self.inventory.damage_armor(amount as u16);
        self.damage_remainder = scaled % 25;
        self.health = 0.max(self.health - scaled / 25);
    }

    pub fn kill(&mut self) {
        self.damage_taken += self.health;
        self.health = 0;
    }

    pub fn set_in_portal(&mut self) {
        if self.time_until_portal > 0 {
            self.time_until_portal = PORTAL_REENTRY_COOLDOWN;
        } else {
            self.in_portal = true;
        }
    }

    pub fn tick_portal(&mut self) -> PortalStep {
        self.prev_time_in_portal = self.time_in_portal;

        let mut step = PortalStep::None;
        if self.in_portal {
            if self.time_in_portal == 0.0 {
                step = PortalStep::Trigger;
            }
            self.time_in_portal += PORTAL_FADE_IN;
            if self.time_in_portal >= 1.0 {
                self.time_in_portal = 1.0;
                self.time_until_portal = PORTAL_REENTRY_COOLDOWN;
                step = PortalStep::Travel;
            }
            self.in_portal = false;
        } else {
            if self.time_in_portal > 0.0 {
                self.time_in_portal -= PORTAL_FADE_OUT;
            }
            if self.time_in_portal < 0.0 {
                self.time_in_portal = 0.0;
            }
        }

        if self.time_until_portal > 0 {
            self.time_until_portal -= 1;
        }
        step
    }

    pub fn portal_overlay(&self, partial: f32) -> f32 {
        self.prev_time_in_portal + (self.time_in_portal - self.prev_time_in_portal) * partial
    }

    pub fn set_health(&mut self, health: i32) {
        let taken = self.health - health;
        if taken <= 0 {
            self.health = health;
            if taken < 0 {
                self.hurt_resistance = HURT_RESISTANCE_TICKS / 2;
            }
            return;
        }

        self.last_damage = taken;
        self.prev_health = self.health;
        self.hurt_resistance = HURT_RESISTANCE_TICKS;
        self.apply_damage(taken);
        self.hurt_time = HURT_ANIMATION_TICKS;
        self.max_hurt_time = HURT_ANIMATION_TICKS;
    }

    pub fn heal(&mut self, amount: i32) {
        if self.health <= 0 {
            return;
        }
        self.health = MAX_HEALTH.min(self.health + amount);
        self.hurt_resistance = HURT_RESISTANCE_TICKS / 2;
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0
    }

    pub fn respawn(&mut self, position: Vec3) {
        let id = self.base.id;
        self.base = Entity::init(position, WIDTH, HEIGHT);
        self.base.id = id;
        self.base.step_height = STEP_HEIGHT;
        self.health = 20;
        self.prev_health = 20;
        self.air = MAX_AIR;
        self.fire = 0;
        self.fall_distance = 0.0;
        self.hurt_resistance = 0;
        self.hurt_time = 0;
        self.max_hurt_time = 0;
        self.attacked_at_yaw = 0.0;
        self.death_time = 0;
        self.last_damage = 0;
        self.damage_remainder = 0;
        self.sleeping = false;
        self.sleep_timer = 0;
        self.bed = None;
        self.bed_offset = [0.0, 0.0];
        self.wake_pending = false;
    }

    pub fn sleep_in_bed_at(
        &mut self,
        world_map: &World,
        dimension: Dimension,
        pos: BlockPos,
    ) -> SleepStatus {
        if self.sleeping || self.is_dead() {
            return SleepStatus::OtherProblem;
        }
        if dimension == Dimension::Nether {
            return SleepStatus::NotPossibleHere;
        }
        if world_map.is_daytime() {
            return SleepStatus::NotPossibleNow;
        }
        if (self.base.position.x - pos.x as f64).abs() > BED_REACH_X {
            return SleepStatus::TooFarAway;
        }
        if (self.base.position.y + EYE_HEIGHT - pos.y as f64).abs() > BED_REACH_Y {
            return SleepStatus::TooFarAway;
        }
        if (self.base.position.z - pos.z as f64).abs() > BED_REACH_X {
            return SleepStatus::TooFarAway;
        }

        self.lay_in_bed(world_map, pos);
        SleepStatus::Ok
    }

    pub fn lay_in_bed(&mut self, world_map: &World, pos: BlockPos) {
        self.base.width = SLEEP_SIZE;
        self.base.height = SLEEP_SIZE;

        let mut toward_x: f64 = 0.5;
        let mut toward_z: f64 = 0.5;
        self.bed_offset = [0.0, 0.0];
        if world_map.get_chunk(pos.x >> 4, pos.z >> 4).is_some() {
            match block::bed_facing(world_map.get_block_metadata(pos)) {
                0 => {
                    toward_z = 0.9;
                    self.bed_offset[1] = -BED_BODY_REACH;
                }
                1 => {
                    toward_x = 0.1;
                    self.bed_offset[0] = BED_BODY_REACH;
                }
                2 => {
                    toward_z = 0.1;
                    self.bed_offset[1] = BED_BODY_REACH;
                }
                3 => {
                    toward_x = 0.9;
                    self.bed_offset[0] = -BED_BODY_REACH;
                }
                _ => {}
            }
        }

        self.tp(Vec3::new(
            pos.x as f64 + toward_x,
            pos.y as f64 + BED_PILLOW_HEIGHT - SLEEP_EYE_HEIGHT,
            pos.z as f64 + toward_z,
        ));

        self.sleeping = true;
        self.sleep_timer = 0;
        self.bed = Some([pos.x, pos.y, pos.z]);
        self.base.motion = Vec3::ZERO;
    }

    pub fn wake_up(
        &mut self,
        world_map: &mut World,
        immediately: bool,
        set_spawn: bool,
    ) -> Result<(), ()> {
        self.base.width = WIDTH;
        self.base.height = HEIGHT;
        self.y_size = 0.0;

        if let Some(spot) = self.bed {
            if world_map.get_block(BlockPos::new(spot[0], spot[1], spot[2])) == block::Block::bed {
                block_update::set_bed_occupied(
                    world_map,
                    BlockPos::new(spot[0], spot[1], spot[2]),
                    false,
                )?;
                let stand = block_update::bed_respawn_spot(
                    world_map,
                    BlockPos::new(spot[0], spot[1], spot[2]),
                    0,
                )
                .unwrap_or([spot[0], spot[1] + 1, spot[2]]);
                self.tp(Vec3::new(
                    stand[0] as f64 + 0.5,
                    stand[1] as f64 + WAKE_STAND_LIFT,
                    stand[2] as f64 + 0.5,
                ));
            }
        }

        self.sleeping = false;
        self.sleep_timer = if immediately { 0 } else { SLEEP_FADE_TICKS };
        if set_spawn {
            self.spawn_point = self.bed;
        }
        Ok(())
    }

    pub fn anchor_y(&self) -> f64 {
        self.base.position.y
            + if self.sleeping {
                SLEEP_EYE_HEIGHT
            } else {
                EYE_HEIGHT
            }
    }

    pub fn is_fully_asleep(&self) -> bool {
        self.sleeping && self.sleep_timer >= SLEEP_FADE_TICKS
    }

    pub fn is_movement_blocked(&self) -> bool {
        self.is_dead() || self.sleeping
    }

    pub fn is_in_bed(&self, world_map: &World) -> bool {
        let Some(spot) = self.bed else {
            return false;
        };
        world_map.get_block(BlockPos::new(spot[0], spot[1], spot[2])) == block::Block::bed
    }

    pub fn bed_orientation_degrees(&self, world_map: &World) -> f32 {
        let Some(spot) = self.bed else {
            return 0.0;
        };
        (match block::bed_facing(
            world_map.get_block_metadata(BlockPos::new(spot[0], spot[1], spot[2])),
        ) {
            0 => 90,
            1 => 0,
            2 => 270,
            _ => 180,
        }) as f32
    }

    pub fn tick_sleep(&mut self) {
        if self.sleeping {
            self.sleep_timer += 1;
            if self.sleep_timer > SLEEP_FADE_TICKS {
                self.sleep_timer = SLEEP_FADE_TICKS;
            }
            return;
        }
        if self.sleep_timer > 0 {
            self.sleep_timer += 1;
            if self.sleep_timer >= SLEEP_WAKE_TICKS {
                self.sleep_timer = 0;
            }
        }
    }

    pub fn tick_sleep_wake(&mut self, world_map: &mut World) -> Result<bool, ()> {
        if !self.sleeping {
            return Ok(false);
        }

        if self.wake_pending {
            self.wake_pending = false;
            self.wake_up(world_map, true, false)?;
        } else if !self.is_in_bed(world_map) {
            self.wake_up(world_map, true, false)?;
        } else if world_map.is_daytime() {
            self.wake_up(world_map, false, true)?;
        } else {
            return Ok(false);
        }

        Ok(true)
    }

    pub fn sleep_fade(&self) -> f32 {
        if self.sleep_timer <= 0 {
            return 0.0;
        }
        let elapsed: f32 = self.sleep_timer as f32;
        let fade = elapsed / SLEEP_FADE_TICKS as f32;
        if fade <= 1.0 {
            return fade;
        }
        1.0 - (elapsed - SLEEP_FADE_TICKS as f32) / 10.0
    }

    pub fn dig_speed_factor(&self, world_map: &World) -> f32 {
        let mut factor: f32 = 1.0;
        if self.is_submerged(world_map) {
            factor /= 5.0;
        }
        if !self.base.on_ground {
            factor /= 5.0;
        }
        factor
    }

    pub fn turn_factor(sensitivity: f32) -> f32 {
        let s = sensitivity * 0.6 + 0.2;
        s * s * s * 8.0
    }

    pub fn turn(&mut self, dx: f32, dy: f32, sensitivity: f32, invert: bool) {
        let factor = Self::turn_factor(sensitivity);
        let pitch_delta = if invert { -dy } else { dy };
        self.yaw += dx * factor * TURN_SCALE;
        self.pitch += pitch_delta * factor * TURN_SCALE;
        self.pitch = self.pitch.clamp(-90.0, 90.0);
    }

    pub fn look_vector(&self) -> [f32; 3] {
        let yaw_rad = self.yaw * std::f32::consts::PI / 180.0;
        let pitch_rad = self.pitch * std::f32::consts::PI / 180.0;
        [
            -yaw_rad.sin() * pitch_rad.cos(),
            -pitch_rad.sin(),
            yaw_rad.cos() * pitch_rad.cos(),
        ]
    }

    pub fn move_direction(&self, strafe: f32, forward: f32) -> [f32; 3] {
        let yaw_rad = self.yaw * std::f32::consts::PI / 180.0;
        let s = yaw_rad.sin();
        let c = yaw_rad.cos();
        let mut dir = [strafe * c - forward * s, 0.0, forward * c + strafe * s];
        let len = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        if len > 1.0 {
            dir[0] /= len;
            dir[2] /= len;
        }
        dir
    }

    pub fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + EYE_HEIGHT - self.y_size,
            self.base.position.z,
        )
    }

    pub fn swing_item(&mut self) {
        self.swing_ticks = -1;
        self.is_swinging = true;
    }

    pub fn tick_swing(&mut self) {
        self.prev_swing_progress = self.swing_progress;
        if self.is_swinging {
            self.swing_ticks += 1;
            if self.swing_ticks >= SWING_DURATION {
                self.swing_ticks = 0;
                self.is_swinging = false;
            }
        } else {
            self.swing_ticks = 0;
        }
        self.swing_progress = self.swing_ticks as f32 / SWING_DURATION as f32;
    }

    pub fn swing_progress(&self, partial_ticks: f32) -> f32 {
        let mut delta = self.swing_progress - self.prev_swing_progress;
        if delta < 0.0 {
            delta += 1.0;
        }
        self.prev_swing_progress + delta * partial_ticks
    }

    pub fn view_rotation(&self) -> Mat4 {
        let degrees = std::f32::consts::PI / 180.0;
        Mat4::rotation_x(self.pitch * degrees).mul(Mat4::rotation_y((self.yaw + 180.0) * degrees))
    }

    pub fn render_eye_position(&self, partial_ticks: f32) -> Vec3 {
        let at = self.base.render_position(partial_ticks);
        let dip = self.prev_y_size + (self.y_size - self.prev_y_size) * partial_ticks as f64;
        Vec3::new(at.x, at.y + EYE_HEIGHT - dip, at.z)
    }

    pub fn sleep_facing_degrees(&self, world_map: &World) -> f32 {
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(self.anchor_y());
        let z = util::floor_double(self.base.position.z);
        if world_map.get_block(BlockPos::new(x, y, z)) != block::Block::bed {
            return 0.0;
        }
        (block::bed_facing(world_map.get_block_metadata(BlockPos::new(x, y, z))) as i32 * 90) as f32
    }

    pub fn camera_rotation(&self, world_map: &World) -> Mat4 {
        if !self.sleeping {
            return self.view_rotation();
        }
        Mat4::rotation_y(self.sleep_facing_degrees(world_map) * std::f32::consts::PI / 180.0)
    }

    pub fn sleep_eye_position(&self, partial_ticks: f32) -> Vec3 {
        let at = self.base.render_position(partial_ticks);
        Vec3::new(at.x, at.y + SLEEP_EYE_HEIGHT + BED_CAMERA_HEIGHT, at.z)
    }

    pub fn is_inside_opaque_block(&self, world_map: &World) -> bool {
        for corner in 0..8 {
            let index: i32 = corner;
            let dx = ((index % 2) as f64 - 0.5) * WIDTH * 0.9;
            let dy = (((index / 2) % 2) as f64 - 0.5) * 0.1;
            let dz = (((index / 4) % 2) as f64 - 0.5) * WIDTH * 0.9;
            let x = util::floor_double(self.base.position.x + dx);
            let y = util::floor_double(self.base.position.y + EYE_HEIGHT + OPAQUE_PROBE_EYE + dy);
            let z = util::floor_double(self.base.position.z + dz);
            if world_map.get_block(BlockPos::new(x, y, z)).is_opaque_cube() {
                return true;
            }
        }
        false
    }

    pub fn third_person_distance(&self, world_map: &World, partial_ticks: f32) -> f64 {
        let degrees = std::f32::consts::PI / 180.0;
        let eye = self.base.render_position(partial_ticks);
        let eye_y = eye.y + EYE_HEIGHT;

        let back_x = (-util::sin(self.yaw * degrees) * util::cos(self.pitch * degrees)) as f64
            * THIRD_PERSON_DISTANCE;
        let back_z = (util::cos(self.yaw * degrees) * util::cos(self.pitch * degrees)) as f64
            * THIRD_PERSON_DISTANCE;
        let back_y = (-util::sin(self.pitch * degrees)) as f64 * THIRD_PERSON_DISTANCE;

        let mut distance = THIRD_PERSON_DISTANCE;
        for corner in 0..8 {
            let index: i32 = corner;
            let dx: f64 = ((index & 1) * 2 - 1) as f64 * CAMERA_PROBE_OFFSET as f64;
            let dy: f64 = ((index >> 1 & 1) * 2 - 1) as f64 * CAMERA_PROBE_OFFSET as f64;
            let dz: f64 = ((index >> 2 & 1) * 2 - 1) as f64 * CAMERA_PROBE_OFFSET as f64;

            let from = Vec3::new(eye.x + dx, eye_y + dy, eye.z + dz);
            let to = Vec3::new(
                eye.x - back_x + dx + dz,
                eye_y - back_y + dy,
                eye.z - back_z + dz,
            );
            let span = Vec3::new(to.x - from.x, to.y - from.y, to.z - from.z);
            let length = (span.x * span.x + span.y * span.y + span.z * span.z).sqrt();
            if length == 0.0 {
                continue;
            }

            let direction = [
                (span.x / length) as f32,
                (span.y / length) as f32,
                (span.z / length) as f32,
            ];
            let Some(hit) = raycast::cast(world_map, from, direction, length) else {
                continue;
            };

            let hit_x = from.x + span.x * (hit.distance / length);
            let hit_y = from.y + span.y * (hit.distance / length);
            let hit_z = from.z + span.z * (hit.distance / length);
            let to_eye_x = hit_x - eye.x;
            let to_eye_y = hit_y - eye_y;
            let to_eye_z = hit_z - eye.z;
            let reached = (to_eye_x * to_eye_x + to_eye_y * to_eye_y + to_eye_z * to_eye_z).sqrt();
            if reached < distance {
                distance = reached;
            }
        }
        distance
    }

    pub fn hurt_matrix(&self, partial_ticks: f32) -> Mat4 {
        let degrees = std::f32::consts::PI / 180.0;
        let mut transform = Mat4::IDENTITY;

        if self.health <= 0 {
            let dying = self.death_time as f32 + partial_ticks;
            transform = transform.mul(Mat4::rotation_z(
                (40.0 - 8000.0 / (dying + 200.0)) * degrees,
            ));
        }

        let elapsed = self.hurt_time as f32 - partial_ticks;
        if elapsed < 0.0 || self.max_hurt_time == 0 {
            return transform;
        }

        let phase = elapsed / self.max_hurt_time as f32;
        let tilt = util::sin(phase * phase * phase * phase * std::f32::consts::PI);
        let yaw = self.attacked_at_yaw;
        transform
            .mul(Mat4::rotation_y(-yaw * degrees))
            .mul(Mat4::rotation_z(-tilt * 14.0 * degrees))
            .mul(Mat4::rotation_y(yaw * degrees))
    }

    pub fn portal_matrix(&self, partial_ticks: f32, ticks: u64) -> Mat4 {
        let overlay = self.portal_overlay(partial_ticks);
        if overlay <= 0.0 {
            return Mat4::IDENTITY;
        }

        let mut squeeze = 5.0 / (overlay * overlay + 5.0) - overlay * 0.04;
        squeeze *= squeeze;

        let degrees = std::f32::consts::PI / 180.0;
        let turned: f32 = (ticks % PORTAL_SPIN_PERIOD) as f32;
        let spin = (turned + partial_ticks) * PORTAL_SPIN_PER_TICK * degrees;

        Mat4::rotation_axis(0.0, 1.0, 1.0, spin)
            .mul(Mat4::scale(1.0 / squeeze, 1.0, 1.0))
            .mul(Mat4::rotation_axis(0.0, 1.0, 1.0, -spin))
    }

    pub fn bob_matrix(&self, partial_ticks: f32) -> Mat4 {
        let step = self.base.distance_walked - self.base.prev_distance_walked;
        let walk = -(self.base.distance_walked + step * partial_ticks);
        let swing = self.prev_camera_yaw + (self.camera_yaw - self.prev_camera_yaw) * partial_ticks;
        let dip =
            self.prev_camera_pitch + (self.camera_pitch - self.prev_camera_pitch) * partial_ticks;

        let phase = walk * std::f32::consts::PI;
        let sway = util::sin(phase) * swing;
        let lift = (util::cos(phase) * swing).abs();
        let tilt = (util::cos(phase - 0.2) * swing).abs() * 5.0;

        let degrees = std::f32::consts::PI / 180.0;
        Mat4::translation(sway * 0.5, -lift, 0.0)
            .mul(Mat4::rotation_z(sway * 3.0 * degrees))
            .mul(Mat4::rotation_x(tilt * degrees))
            .mul(Mat4::rotation_x(dip * degrees))
    }
}

pub const SWING_DURATION: i32 = 8;

const OPAQUE_PROBE_EYE: f64 = 0.12;

pub const THIRD_PERSON_DISTANCE: f64 = 4.0;
const CAMERA_PROBE_OFFSET: f32 = 0.1;

const PORTAL_SPIN_PER_TICK: f32 = 20.0;
const PORTAL_SPIN_PERIOD: u64 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalStep {
    None,
    Trigger,
    Travel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepStatus {
    Ok,
    NotPossibleHere,
    NotPossibleNow,
    TooFarAway,
    OtherProblem,
}

impl HasBase for Player {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }
}

impl RemoteBody for Player {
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

impl RenderYawBody for Player {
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

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block;
    use rosebed_inventory::inventory::{ArmorSlot, Id, Stack};
    use rosebed_item::item::Item;
    use rosebed_world::world::SoundSink;

    /// The real `World` sound sink is a context pointer plus callbacks; this is
    /// the test plumbing that records what the player played.
    #[derive(Clone, Copy, Debug)]
    struct Played {
        sound: assets::Sound,
        volume: f32,
        pitch: f32,
    }

    #[derive(Default)]
    struct SoundLog {
        played: std::cell::RefCell<Vec<Played>>,
    }

    fn record_sound(context: *mut (), sound: assets::Sound, _: Vec3, volume: f32, pitch: f32) {
        let log = unsafe { &*(context as *const SoundLog) };
        log.played.borrow_mut().push(Played {
            sound,
            volume,
            pitch,
        });
    }

    fn ignore_record(_: *mut (), _: Option<&[u8]>, _: BlockPos) {}

    impl SoundLog {
        fn sink(&self) -> SoundSink {
            SoundSink {
                context: self as *const SoundLog as *mut (),
                play_sound: record_sound,
                play_record: ignore_record,
            }
        }
    }

    fn flooded_world(surface_y: u32) -> World {
        let mut w = world::testing::flat_world(1);
        let chunk = w.get_chunk_mut(0, 0).unwrap();
        for x in 0..16 {
            for z in 0..16 {
                let mut y: u32 = 1;
                while y < surface_y {
                    chunk.set_block(x, y, z, Block::stationary_water);
                    y += 1;
                }
            }
        }
        w
    }

    fn lava_world(surface_y: u32) -> World {
        let mut w = world::testing::flat_world(1);
        let chunk = w.get_chunk_mut(0, 0).unwrap();
        for x in 0..16 {
            for z in 0..16 {
                let mut y: u32 = 1;
                while y < surface_y {
                    chunk.set_block(x, y, z, Block::stationary_lava);
                    y += 1;
                }
            }
        }
        w
    }

    fn bed_world(facing: u8) -> World {
        let mut w = world::testing::flat_world(2);

        let step = block::bed_step(facing);
        w.set_block(BlockPos::new(8, 2, 8), Block::bed);
        w.set_block_metadata(BlockPos::new(8, 2, 8), facing | block::bed_pillow_bit);
        w.set_block(BlockPos::new(8 + step[0], 2, 8 + step[1]), Block::bed);
        w.set_block_metadata(BlockPos::new(8 + step[0], 2, 8 + step[1]), facing);
        w.time = 14000;
        w.skylight_subtracted = 11;
        w
    }

    #[test]
    fn a_rider_still_burns_in_lava_and_still_falls_out_of_the_world() {
        let mut w = world::testing::flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::stationary_lava);

        let mut burning = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        burning.riding = 1;
        burning.tick_ridden(&w, 0.0, 0.0);
        assert_eq!(16, burning.health);
        assert_eq!(LAVA_FIRE_TICKS, burning.fire);

        let mut falling = Player::spawn(Vec3::new(8.0, -70.0, 8.0));
        falling.riding = 1;
        falling.tick_ridden(&w, 0.0, 0.0);
        assert_eq!(16, falling.health);
    }

    #[test]
    fn the_void_grinds_a_falling_player_down_to_nothing() {
        let w = world::testing::flat_world(1);

        let mut player = Player::spawn(Vec3::new(8.0, -70.0, 8.0));
        player.tick(&w, 0.0, 0.0, false, false);
        assert_eq!(16, player.health);

        for _ in 0..100 {
            player.tick(&w, 0.0, 0.0, false, false);
        }
        assert!(player.is_dead());
    }

    #[test]
    fn a_cactus_pricks_the_player_perched_on_it() {
        let mut w = world::testing::flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::cactus);

        let mut pricked = Player::spawn(Vec3::new(8.0, 2.0 - 1.0 / 16.0, 8.0));
        pricked.base.on_ground = true;
        pricked.tick(&w, 0.0, 0.0, false, false);
        assert_eq!(19, pricked.health);
        assert!((pricked.base.position.y - (2.0 - 1.0 / 16.0)).abs() < 1.0e-9);

        let mut spared = Player::spawn(Vec3::new(4.0, 1.0, 4.0));
        spared.base.on_ground = true;
        spared.tick(&w, 0.0, 0.0, false, false);
        assert_eq!(20, spared.health);
    }

    #[test]
    fn a_player_pressed_against_a_ladder_climbs_it_instead_of_sliding_down() {
        let mut w = world::testing::flat_world(1);
        for y in 1..9 {
            w.set_block(BlockPos::new(8, y, 9), Block::stone);
            w.set_block(BlockPos::new(8, y, 8), Block::ladder);
            w.set_block_metadata(BlockPos::new(8, y, 8), 2);
        }

        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;
        for _ in 0..30 {
            player.tick(&w, 0.0, 1.0, false, false);
        }

        assert!(player.base.position.y > 3.0);
        assert!(player.base.blocked_horizontally);
        assert!((player.fall_distance - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_sneaking_player_holds_still_on_a_ladder_rather_than_sliding_down_it() {
        let mut w = world::testing::flat_world(1);
        for y in 1..9 {
            w.set_block(BlockPos::new(8, y, 9), Block::stone);
            w.set_block(BlockPos::new(8, y, 8), Block::ladder);
            w.set_block_metadata(BlockPos::new(8, y, 8), 2);
        }

        let mut clinging = Player::spawn(Vec3::new(8.0, 3.0, 8.0));
        for _ in 0..5 {
            clinging.tick(&w, 0.0, 0.0, false, true);
        }
        assert!((clinging.base.position.y - 3.0).abs() < 1.0e-9);

        let mut slipping = Player::spawn(Vec3::new(8.0, 3.0, 8.0));
        for _ in 0..5 {
            slipping.tick(&w, 0.0, 0.0, false, false);
        }
        assert!(slipping.base.position.y < 3.0);

        let before = slipping.base.position.y;
        slipping.tick(&w, 0.0, 0.0, false, false);
        assert!((before - slipping.base.position.y - block::ladder_climb_cap).abs() < 1.0e-9);
    }

    #[test]
    fn the_block_underfoot_decides_how_much_momentum_a_tick_keeps() {
        let mut w = world::testing::flat_world(1);

        let mut on_stone = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        on_stone.base.on_ground = true;
        on_stone.base.motion.z = 0.1;
        on_stone.tick(&w, 0.0, 0.0, false, false);

        w.set_block(BlockPos::new(8, 0, 8), Block::ice);
        let mut on_ice = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        on_ice.base.on_ground = true;
        on_ice.base.motion.z = 0.1;
        on_ice.tick(&w, 0.0, 0.0, false, false);

        assert!(
            (on_stone.base.motion.z - 0.1 * (block::default_slipperiness * AIR_FRICTION) as f64)
                .abs()
                < 1.0e-9
        );
        assert!(
            (on_ice.base.motion.z - 0.1 * (block::ice_slipperiness * AIR_FRICTION) as f64).abs()
                < 1.0e-9
        );
    }

    #[test]
    fn walking_accelerates_less_on_ice_than_on_stone() {
        let mut w = world::testing::flat_world(1);

        let mut on_stone = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        on_stone.base.on_ground = true;
        on_stone.tick(&w, 0.0, 1.0, false, false);

        w.set_block(BlockPos::new(8, 0, 8), Block::ice);
        let mut on_ice = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        on_ice.base.on_ground = true;
        on_ice.tick(&w, 0.0, 1.0, false, false);

        assert!(on_ice.base.motion.z < on_stone.base.motion.z);
    }

    #[test]
    fn bobbing_sways_to_both_sides_and_never_lifts_the_camera() {
        let mut player = Player::spawn(Vec3::new(0.0, 0.0, 0.0));
        player.camera_yaw = 0.1;
        player.prev_camera_yaw = 0.1;

        let mut swayed_left = false;
        let mut swayed_right = false;
        let mut walked: f32 = 0.0;
        while walked < 4.0 {
            player.base.prev_distance_walked = walked;
            player.base.distance_walked = walked;
            let bob: [f32; 16] = player.bob_matrix(0.0).m;
            if bob[12] < -1.0e-4 {
                swayed_left = true;
            }
            if bob[12] > 1.0e-4 {
                swayed_right = true;
            }
            assert!(bob[13] <= 1.0e-6);
            walked += 0.05;
        }

        assert!(swayed_left);
        assert!(swayed_right);
    }

    #[test]
    fn a_player_in_water_sinks_far_more_slowly_than_one_falling_through_air() {
        let w = flooded_world(20);

        let mut swimmer = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        swimmer.tick(&w, 0.0, 0.0, false, false);
        assert!(swimmer.base.in_water);
        assert!((swimmer.base.motion.y - (-LIQUID_GRAVITY)).abs() < 1.0e-9);

        let mut faller = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        faller.tick(&w, 0.0, 0.0, false, false);
        assert!(!faller.base.in_water);
        assert!(faller.base.motion.y < swimmer.base.motion.y);
    }

    #[test]
    fn burning_outside_lava_costs_half_a_heart_a_second_until_the_flames_die() {
        let w = world::testing::flat_world(1);

        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;
        player.fire = 40;

        for _ in 0..40 {
            player.tick(&w, 0.0, 0.0, false, false);
        }
        assert_eq!(-FIRE_RESISTANCE, player.fire);
        assert_eq!(18, player.health);
    }

    #[test]
    fn a_player_crossing_fire_is_scorched_and_only_catches_alight_once_resistance_runs_out() {
        let mut w = world::testing::flat_world(1);

        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;

        player.tick(&w, 0.0, 0.0, false, false);
        assert_eq!(-FIRE_RESISTANCE, player.fire);
        assert_eq!(MAX_HEALTH, player.health);

        w.set_block(BlockPos::new(8, 1, 8), Block::fire);
        player.tick(&w, 0.0, 0.0, false, false);
        assert_eq!(-FIRE_RESISTANCE + 1, player.fire);
        assert_eq!(MAX_HEALTH - BURN_DAMAGE, player.health);

        for _ in 0..FIRE_RESISTANCE - 1 {
            player.tick(&w, 0.0, 0.0, false, false);
        }
        assert_eq!(entity::CAUGHT_FIRE_TICKS, player.fire);
    }

    #[test]
    fn wading_through_lava_is_slower_than_swimming_the_same_input() {
        let flooded = flooded_world(20);
        let mut swimmer = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        swimmer.tick(&flooded, 0.0, 1.0, false, false);

        let molten = lava_world(20);
        let mut waders = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        waders.tick(&molten, 0.0, 1.0, false, false);

        assert!(waders.base.motion.z < swimmer.base.motion.z);
        assert!(
            (swimmer.base.motion.z * LAVA_DRAG / WATER_DRAG - waders.base.motion.z).abs() < 1.0e-9
        );
    }

    #[test]
    fn swimming_forward_is_slower_than_walking_the_same_input_on_land() {
        let dry = world::testing::flat_world(1);
        let mut walker = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        walker.base.on_ground = true;
        walker.tick(&dry, 0.0, 1.0, false, false);

        let flooded = flooded_world(20);
        let mut swimmer = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        swimmer.tick(&flooded, 0.0, 1.0, false, false);

        assert!(swimmer.base.position.z - 8.0 < walker.base.position.z - 8.0);
    }

    #[test]
    fn air_holds_for_300_ticks_underwater_and_then_drowning_starts() {
        let w = flooded_world(20);

        let mut player = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        player.base.motion = Vec3::ZERO;

        for _ in 0..MAX_AIR {
            player.update_air(&w);
            player.base.position.y = 10.0;
        }
        assert_eq!(20, player.health);
        assert_eq!(0, player.air);

        for _ in 0..20 {
            player.update_air(&w);
        }
        assert_eq!(18, player.health);
        assert_eq!(0, player.air);
    }

    #[test]
    fn the_drowning_flag_is_raised_only_on_the_tick_the_lungs_give_out() {
        let w = flooded_world(20);

        let mut player = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        for _ in 0..MAX_AIR + 19 {
            player.drowned = false;
            player.update_air(&w);
            assert!(!player.drowned);
        }

        player.update_air(&w);
        assert!(player.drowned);

        player.tick(&w, 0.0, 0.0, false, false);
        assert!(!player.drowned);
    }

    #[test]
    fn a_fall_costs_half_a_heart_for_every_block_past_the_third() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 20.0, 8.0));
        player.update_fall_state(&w, -2.0);
        player.update_fall_state(&w, -3.5);
        player.base.on_ground = true;
        player.update_fall_state(&w, 0.0);

        assert_eq!(17, player.health);
        assert_eq!(3, player.damage_taken);
        assert!((player.fall_distance - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_three_block_drop_is_walked_away_from_unhurt() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 20.0, 8.0));
        player.update_fall_state(&w, -3.0);
        player.base.on_ground = true;
        player.update_fall_state(&w, 0.0);

        assert_eq!(20, player.health);
        assert!((player.fall_distance - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_fall_of_two_blocks_or_more_is_counted_as_distance_fallen() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 20.0, 8.0));
        player.update_fall_state(&w, -1.5);
        player.base.on_ground = true;
        player.update_fall_state(&w, 0.0);
        assert!((player.distance_fallen - 0.0).abs() < 1.0e-6);

        player.base.on_ground = false;
        player.update_fall_state(&w, -2.5);
        player.base.on_ground = true;
        player.update_fall_state(&w, 0.0);
        assert!((player.distance_fallen - 2.5).abs() < 1.0e-6);
    }

    #[test]
    fn killing_outright_empties_the_health_bar_armour_or_no_armour() {
        let mut player = Player::spawn(Vec3::new(8.0, 20.0, 8.0));
        player.inventory.armor[0] = Some(Stack {
            id: Id::Item(Item::helmet_diamond),
            count: 1,
            meta: 0,
        });
        player.health = 7;
        player.kill();

        assert!(player.is_dead());
        assert_eq!(0, player.health);
        assert_eq!(7, player.damage_taken);
        assert!(player.inventory.armor[0].is_some());
    }

    #[test]
    fn respawning_restores_health_and_air_and_forgets_the_fall() {
        let mut player = Player::spawn(Vec3::new(8.0, 20.0, 8.0));
        player.health = 0;
        player.air = 0;
        player.fall_distance = 12.0;
        player.damage_remainder = 17;
        player.base.motion = Vec3::new(0.0, -3.0, 0.0);
        player.inventory.slots[0] = Some(Stack {
            id: Id::Block(Block::stone),
            count: 1,
            meta: 0,
        });

        player.respawn(Vec3::new(1.5, 64.0, 2.5));

        assert!(!player.is_dead());
        assert_eq!(20, player.health);
        assert_eq!(MAX_AIR, player.air);
        assert_eq!(0, player.damage_remainder);
        assert!((player.fall_distance - 0.0).abs() < 1.0e-6);
        assert_eq!(64.0, player.base.position.y);
        assert_eq!(64.0, player.base.prev_position.y);
        assert_eq!(0.0, player.base.motion.y);
        assert_eq!(STEP_HEIGHT, player.base.step_height);
        assert!(player.inventory.slots[0].is_some());
    }

    #[test]
    fn falling_out_of_the_sky_hurts_on_landing() {
        let w = world::testing::flat_world(1);

        let mut player = Player::spawn(Vec3::new(8.0, 30.0, 8.0));
        for _ in 0..200 {
            player.tick(&w, 0.0, 0.0, false, false);
            if player.base.on_ground {
                break;
            }
        }

        assert!(player.base.on_ground);
        assert!(player.health < 20);
        assert!((player.fall_distance - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn hitting_water_cancels_the_fall_instead_of_hurting() {
        let w = flooded_world(8);

        let mut player = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        for _ in 0..200 {
            player.tick(&w, 0.0, 0.0, false, false);
            if player.base.on_ground {
                break;
            }
        }

        assert!(player.base.on_ground);
        assert_eq!(20, player.health);
    }

    #[test]
    fn a_full_diamond_suit_soaks_four_fifths_of_a_hit_and_wears_down_doing_it() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        for (slot, id) in [
            (ArmorSlot::Helmet, Item::helmet_diamond),
            (ArmorSlot::Chestplate, Item::chestplate_diamond),
            (ArmorSlot::Leggings, Item::leggings_diamond),
            (ArmorSlot::Boots, Item::boots_diamond),
        ] {
            *player.inventory.armor_slot(slot) = Some(Stack {
                id: Id::Item(id),
                count: 1,
                meta: 0,
            });
        }
        assert_eq!(20, player.inventory.total_armor_value());

        player.hurt(&w, 10);
        assert_eq!(18, player.health);
        assert_eq!(
            10,
            player
                .inventory
                .armor_slot(ArmorSlot::Helmet)
                .as_ref()
                .unwrap()
                .meta
        );
    }

    #[test]
    fn the_twenty_fifths_armour_rounds_away_carry_into_the_next_hit() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        *player.inventory.armor_slot(ArmorSlot::Chestplate) = Some(Stack {
            id: Id::Item(Item::chestplate_iron),
            count: 1,
            meta: 0,
        });

        player.apply_damage(2);
        assert_eq!(19, player.health);
        assert_eq!(9, player.damage_remainder);

        player.apply_damage(2);
        assert_eq!(18, player.health);
        assert_eq!(20, player.damage_remainder);
    }

    #[test]
    fn a_second_hit_inside_the_resistance_window_is_shrugged_off_unless_it_is_harder() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));

        player.hurt(&w, 4);
        assert_eq!(16, player.health);

        player.hurt(&w, 4);
        assert_eq!(16, player.health);

        player.hurt(&w, 6);
        assert_eq!(14, player.health);
    }

    #[test]
    fn a_sneaking_player_will_not_walk_off_the_edge_of_a_block() {
        let mut w = world::testing::flat_world(0);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 0, 8, Block::stone);

        let mut sneaker = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        sneaker.base.on_ground = true;
        for _ in 0..40 {
            sneaker.tick(&w, 0.0, 1.0, false, true);
        }
        assert!(sneaker.base.on_ground);
        assert!((sneaker.base.position.y - 1.0).abs() < 1.0e-9);
        assert!(sneaker.base.position.z < 9.3);

        let mut walker = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        walker.base.on_ground = true;
        for _ in 0..40 {
            walker.tick(&w, 0.0, 1.0, false, false);
        }
        assert!(walker.base.position.y < 1.0);
    }

    #[test]
    fn sneaking_dips_the_camera_a_fifth_of_a_block_and_eases_back_up() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;

        player.tick(&w, 0.0, 0.0, false, true);
        assert!((player.eye_position().y - (1.0 + EYE_HEIGHT - 0.2)).abs() < 1.0e-9);

        player.tick(&w, 0.0, 0.0, false, false);
        assert!((player.eye_position().y - (1.0 + EYE_HEIGHT - 0.08)).abs() < 1.0e-9);
    }

    #[test]
    fn surfacing_refills_the_air_supply_immediately() {
        let w = flooded_world(20);

        let mut player = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        for _ in 0..50 {
            player.update_air(&w);
        }
        assert!(player.air < MAX_AIR);

        player.base.position.y = 40.0;
        player.update_air(&w);
        assert_eq!(MAX_AIR, player.air);
    }

    #[test]
    fn the_body_turns_to_follow_the_direction_of_travel() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;

        for _ in 0..20 {
            player.tick(&w, 0.0, 1.0, false, false);
        }

        assert!(player.base.position.z > 8.0);
        assert!((entity::wrap_degrees(player.render_yaw) - 0.0).abs() < 1.0e-3);
    }

    #[test]
    fn the_head_never_twists_more_than_75_degrees_away_from_the_body() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;

        player.yaw = 170.0;
        player.tick(&w, 0.0, 0.0, false, false);

        assert!((entity::wrap_degrees(player.yaw - player.render_yaw)).abs() <= 75.0 + 1.0e-3);
    }

    #[test]
    fn walking_builds_up_the_limb_swing_standing_still_lets_it_fall_away() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.base.on_ground = true;

        for _ in 0..20 {
            player.tick(&w, 0.0, 1.0, false, false);
        }
        let walking = player.limb_swing_amount;
        assert!(walking > 0.3);

        for _ in 0..20 {
            player.tick(&w, 0.0, 0.0, false, false);
        }
        assert!(player.limb_swing_amount < walking * 0.1);
    }

    #[test]
    fn the_third_person_camera_stops_short_of_a_wall_behind_the_player() {
        let mut w = world::testing::flat_world(1);
        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for y in 0..6 {
                chunk.set_block(8, y, 5, Block::stone);
            }
        }

        let mut player = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        player.yaw = 0.0;

        let pulled = player.third_person_distance(&w, 0.0);
        assert!(pulled < THIRD_PERSON_DISTANCE);
        assert!(pulled > 0.0);
    }

    #[test]
    fn a_player_walks_up_a_slab_without_jumping() {
        let mut w = world::testing::flat_world(1);
        w.set_block(BlockPos::new(10, 1, 8), Block::slab);

        let mut player = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        player.base.on_ground = true;
        player.yaw = -90.0;

        for _ in 0..14 {
            player.tick(&w, 0.0, 1.0, false, false);
            assert!(!player.jumped);
        }

        assert!(player.base.position.x > 10.0);
        assert!((player.base.position.y - 1.5).abs() < 1.0e-9);
    }

    #[test]
    fn a_player_climbs_a_stairs_tread_and_back_in_two_steps_never_jumping() {
        let mut w = world::testing::flat_world(1);
        w.set_block_and_metadata_with_notify(BlockPos::new(10, 1, 8), Block::stairs_cobblestone, 0);

        let mut player = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        player.base.on_ground = true;
        player.yaw = -90.0;

        let mut reached_tread = false;
        for _ in 0..16 {
            player.tick(&w, 0.0, 1.0, false, false);
            assert!(!player.jumped);
            if player.base.position.y == 1.5 {
                reached_tread = true;
            }
        }

        assert!(reached_tread);
        assert!((player.base.position.y - 2.0).abs() < 1.0e-9);
        assert!(player.base.position.x > 10.0);
    }

    #[test]
    fn without_step_height_the_same_slab_stops_the_player_where_they_stand() {
        let mut w = world::testing::flat_world(1);
        w.set_block(BlockPos::new(10, 1, 8), Block::slab);

        let mut player = Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        player.base.step_height = 0.0;
        player.base.on_ground = true;
        player.yaw = -90.0;

        for _ in 0..14 {
            player.tick(&w, 0.0, 1.0, false, false);
        }

        assert!((player.base.position.y - 1.0).abs() < 1.0e-9);
        assert!(player.base.position.x < 10.0);
    }

    #[test]
    fn healing_tops_out_at_full_health_and_never_revives_the_dead() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));

        player.health = 14;
        player.heal(3);
        assert_eq!(17, player.health);

        player.heal(9);
        assert_eq!(20, player.health);

        player.health = 0;
        player.heal(3);
        assert_eq!(0, player.health);
    }

    #[test]
    fn a_hit_that_lands_cries_out_and_one_shrugged_off_inside_the_resistance_window_stays_quiet() {
        let mut w = world::testing::flat_world(1);
        let log = SoundLog::default();
        w.sound_sink = Some(log.sink());

        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.hurt(&w, 4);

        {
            let heard = log.played.borrow();
            assert_eq!(1, heard.len());
            assert_eq!(assets::sounds::random::HURT.key, heard[0].sound.key);
            assert_eq!(HURT_SOUND_VOLUME, heard[0].volume);
            assert!(heard[0].pitch >= 0.8 && heard[0].pitch <= 1.2);
        }

        player.hurt(&w, 4);
        assert_eq!(1, log.played.borrow().len());

        player.hurt(&w, 6);
        assert_eq!(1, log.played.borrow().len());
    }

    #[test]
    fn taking_a_hit_starts_a_ten_tick_hurt_animation_and_remembers_the_health_before_it() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.hurt(&w, 4);

        assert_eq!(20, player.prev_health);
        assert_eq!(16, player.health);
        assert_eq!(10, player.hurt_time);
        assert_eq!(10, player.max_hurt_time);
        assert!(player.attacked_at_yaw == 0.0 || player.attacked_at_yaw == 180.0);
    }

    #[test]
    fn a_hit_shrugged_off_inside_the_resistance_window_does_not_restart_the_animation() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.hurt(&w, 4);
        player.hurt_time = 3;
        player.hurt(&w, 6);

        assert_eq!(20, player.prev_health);
        assert_eq!(14, player.health);
        assert_eq!(3, player.hurt_time);
    }

    #[test]
    fn the_hurt_camera_rolls_out_and_back_over_the_animation() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.hurt(&w, 4);
        player.attacked_at_yaw = 0.0;

        assert!(player.hurt_matrix(0.0).m[1].abs() < 1.0e-3);

        let mut peak: f32 = 0.0;
        let mut remaining: i32 = 10;
        while remaining >= 0 {
            player.hurt_time = remaining;
            peak = peak.min(player.hurt_matrix(0.0).m[1]);
            remaining -= 1;
        }
        assert!(peak < -0.2);

        player.hurt_time = 0;
        assert_eq!(Mat4::IDENTITY.m, player.hurt_matrix(0.0).m);
    }

    #[test]
    fn the_attacked_yaw_flips_which_way_the_camera_rolls() {
        let w = world::testing::flat_world(1);
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.hurt(&w, 4);
        player.hurt_time = 5;

        player.attacked_at_yaw = 0.0;
        let left = player.hurt_matrix(0.5);
        player.attacked_at_yaw = 180.0;
        let right = player.hurt_matrix(0.5);

        assert!((left.m[1] - -right.m[1]).abs() < 1.0e-5);
    }

    #[test]
    fn a_dead_players_camera_keeps_tilting_toward_forty_degrees() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.health = 0;

        player.death_time = 1;
        let early = player.hurt_matrix(0.0);
        player.death_time = 200;
        let late = player.hurt_matrix(0.0);

        assert!(early.m[1] > 0.0);
        assert!(late.m[1] > early.m[1]);
    }

    #[test]
    fn a_respawning_player_keeps_the_id_the_world_knows_it_by() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.base.id = 12;

        player.kill();
        player.respawn(Vec3::new(8.0, 70.0, 8.0));

        assert_eq!(12, player.base.id);
        assert_eq!(20, player.health);
        assert!((player.base.position.x - 8.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_players_name_is_kept_clipped_to_what_the_protocol_allows() {
        let mut player = Player::spawn(Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(&b""[..], player.name.text());

        player.name.set(b"Notch");
        assert_eq!(&b"Notch"[..], player.name.text());
        assert!(player.name.eql(b"Notch"));
        assert!(!player.name.eql(b"notch"));

        player.name.set(&[b'a'; MAX_NAME + 4]);
        assert_eq!(MAX_NAME, player.name.text().len());
    }

    #[test]
    fn a_respawning_player_keeps_its_name_along_with_its_id() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.base.id = 3;
        player.name.set(b"Steve");

        player.kill();
        player.respawn(Vec3::new(1.0, 2.0, 3.0));

        assert_eq!(&b"Steve"[..], player.name.text());
        assert_eq!(3, player.base.id);
    }

    #[test]
    fn a_portal_fades_in_over_eighty_ticks_then_sends_the_player_through() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.time_until_portal = 0;

        let mut ticks: u32 = 0;
        while ticks < 200 {
            player.set_in_portal();
            if player.tick_portal() == PortalStep::Travel {
                break;
            }
            ticks += 1;
        }

        assert_eq!(80, ticks);
        assert_eq!(1.0, player.time_in_portal);
        assert_eq!(PORTAL_REENTRY_COOLDOWN - 1, player.time_until_portal);
    }

    #[test]
    fn stepping_out_of_a_portal_fades_the_overlay_back_out_four_times_as_fast() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.time_in_portal = 1.0;
        player.time_until_portal = 0;

        let _ = player.tick_portal();
        assert!((player.time_in_portal - 0.95).abs() < 1.0e-6);
        assert!((player.prev_time_in_portal - 1.0).abs() < 1.0e-6);

        for _ in 0..40 {
            let _ = player.tick_portal();
        }
        assert_eq!(0.0, player.time_in_portal);
    }

    #[test]
    fn the_cooldown_after_a_trip_stops_the_player_bouncing_straight_back() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));

        assert_eq!(PORTAL_COOLDOWN, player.time_until_portal);
        player.set_in_portal();
        assert!(!player.in_portal);
        assert_eq!(PORTAL_REENTRY_COOLDOWN, player.time_until_portal);

        for _ in 0..PORTAL_REENTRY_COOLDOWN {
            let _ = player.tick_portal();
        }
        player.set_in_portal();
        assert!(player.in_portal);
    }

    #[test]
    fn the_portal_warp_stretches_the_view_sideways_as_the_trip_fills_up() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));

        player.prev_time_in_portal = 0.5;
        player.time_in_portal = 0.5;
        let halfway = player.portal_matrix(0.0, 0);

        player.prev_time_in_portal = 1.0;
        player.time_in_portal = 1.0;
        let full = player.portal_matrix(0.0, 0);

        assert!(halfway.m[0] > 1.0);
        assert!(full.m[0] > halfway.m[0]);
        assert!((full.m[5] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn the_warp_spins_with_the_clock_and_repeats_every_eighteen_ticks() {
        let mut player = Player::spawn(Vec3::new(0.0, 64.0, 0.0));
        player.prev_time_in_portal = 1.0;
        player.time_in_portal = 1.0;

        let first = player.portal_matrix(0.0, 3);
        let wrapped = player.portal_matrix(0.0, 3 + PORTAL_SPIN_PERIOD);
        let turned = player.portal_matrix(0.0, 4);

        for i in 0..16 {
            assert!((first.m[i] - wrapped.m[i]).abs() < 1.0e-5);
        }
        assert!((first.m[1] - turned.m[1]).abs() > 1.0e-4);
    }

    #[test]
    fn a_bed_at_night_takes_the_player_and_puts_them_on_the_pillow() {
        let w = bed_world(0);

        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        assert_eq!(
            SleepStatus::Ok,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );
        assert!(player.sleeping);
        assert_eq!(Some([8, 2, 8]), player.bed);
        assert!((player.base.position.y - (2.0 + 15.0 / 16.0 - 0.2)).abs() < 1.0e-9);
        assert!((player.base.position.z - 8.9).abs() < 1.0e-6);
        assert_eq!(SLEEP_SIZE, player.base.height);
    }

    #[test]
    fn daylight_distance_and_the_nether_each_refuse_the_bed_for_their_own_reason() {
        let mut w = bed_world(0);

        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        assert_eq!(
            SleepStatus::NotPossibleHere,
            player.sleep_in_bed_at(&w, Dimension::Nether, BlockPos::new(8, 2, 8))
        );

        let mut far = Player::spawn(Vec3::new(20.5, 2.0, 8.5));
        assert_eq!(
            SleepStatus::TooFarAway,
            far.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );

        w.skylight_subtracted = 0;
        assert_eq!(
            SleepStatus::NotPossibleNow,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );

        w.skylight_subtracted = 11;
        assert_eq!(
            SleepStatus::Ok,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );
        assert_eq!(
            SleepStatus::OtherProblem,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );
    }

    #[test]
    fn the_sleep_timer_fills_over_a_hundred_ticks_and_drains_over_ten_more() {
        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        player.sleeping = true;

        for _ in 0..SLEEP_FADE_TICKS {
            player.tick_sleep();
        }
        assert!(player.is_fully_asleep());
        assert!((player.sleep_fade() - 1.0).abs() < 1.0e-6);

        player.tick_sleep();
        assert_eq!(SLEEP_FADE_TICKS, player.sleep_timer);

        player.sleeping = false;
        for _ in 0..SLEEP_WAKE_TICKS - SLEEP_FADE_TICKS - 1 {
            player.tick_sleep();
        }
        assert!(player.sleep_timer > 0);
        assert!(player.sleep_fade() < 1.0);

        player.tick_sleep();
        assert_eq!(0, player.sleep_timer);
        assert_eq!(0.0, player.sleep_fade());
    }

    #[test]
    fn waking_clears_the_occupied_bit_restores_the_box_and_claims_the_bed_as_spawn() {
        let mut w = bed_world(0);

        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        assert_eq!(
            SleepStatus::Ok,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );
        block_update::set_bed_occupied(&mut w, BlockPos::new(8, 2, 8), true).unwrap();

        player.wake_up(&mut w, false, true).unwrap();
        assert!(!player.sleeping);
        assert!(!block::bed_is_occupied(
            w.get_block_metadata(BlockPos::new(8, 2, 8))
        ));
        assert_eq!(HEIGHT, player.base.height);
        assert_eq!(Some([8, 2, 8]), player.spawn_point);
        assert_eq!(SLEEP_FADE_TICKS, player.sleep_timer);
    }

    #[test]
    fn the_sleeping_camera_looks_down_the_bed_and_ignores_where_the_mouse_points() {
        let w = bed_world(2);

        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        assert_eq!(
            SleepStatus::Ok,
            player.sleep_in_bed_at(&w, Dimension::Overworld, BlockPos::new(8, 2, 8))
        );
        player.base.prev_position = player.base.position;

        let settled = player.camera_rotation(&w);
        player.yaw = 137.0;
        player.pitch = -42.0;
        let turned = player.camera_rotation(&w);

        for cell in 0..16 {
            assert!((settled.m[cell] - turned.m[cell]).abs() < 1.0e-6);
        }

        assert!((player.sleep_facing_degrees(&w) - 180.0).abs() < 1.0e-6);
    }

    #[test]
    fn an_awake_players_camera_still_follows_the_mouse() {
        let w = bed_world(0);

        let mut player = Player::spawn(Vec3::new(8.5, 2.0, 8.5));
        let settled = player.camera_rotation(&w);
        player.yaw = 137.0;
        let turned = player.camera_rotation(&w);

        let mut moved = false;
        for cell in 0..16 {
            if (settled.m[cell] - turned.m[cell]).abs() > 1.0e-4 {
                moved = true;
            }
        }
        assert!(moved);
    }

    #[test]
    fn jump_lifts_a_flying_player_and_sneak_lowers_them() {
        let w = world::testing::flat_world(1);

        let mut rising = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        rising.flying = true;
        rising.tick(&w, 0.0, 0.0, true, false);
        assert!((rising.base.position.y - (40.0 + FLY_LIFT)).abs() < 1.0e-9);

        let mut sinking = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        sinking.flying = true;
        sinking.tick(&w, 0.0, 0.0, false, true);
        assert!((sinking.base.position.y - (40.0 - FLY_LIFT)).abs() < 1.0e-9);
    }

    #[test]
    fn flight_cancels_the_fall_the_player_was_already_taking() {
        let w = world::testing::flat_world(1);

        let mut player = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        for _ in 0..30 {
            player.tick(&w, 0.0, 0.0, false, false);
        }
        assert!(player.fall_distance > SAFE_FALL_DISTANCE);

        player.flying = true;
        player.tick(&w, 0.0, 0.0, false, false);
        assert!(player.fall_distance < SAFE_FALL_DISTANCE);
        assert_eq!(MAX_HEALTH, player.health);
    }
}
