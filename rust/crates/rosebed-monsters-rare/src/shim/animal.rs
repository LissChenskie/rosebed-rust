//! Adapter over the real `rosebed-animal` port.
//!
//! `Animal`, `Spec`, `Movement`, `PlayerView`, `Players`, `Attacker`, `Chase`,
//! `spawn` and the pathfinding bridge are `rosebed_animal::animal`. Only the
//! lowercase aliases the Zig-style call sites use stay here.

pub use rosebed_animal::animal::*;

pub use rosebed_entity::entity::Id as EntityId;

pub const no_id: EntityId = rosebed_entity::entity::NO_ID;

pub const max_air: i32 = MAX_AIR;
pub const passive_talk_interval: i32 = PASSIVE_TALK_INTERVAL;
pub const chase_path_range: f32 = CHASE_PATH_RANGE;
pub const default_look_pitch_speed: f32 = DEFAULT_LOOK_PITCH_SPEED;
pub const living_sound_roll: i32 = LIVING_SOUND_ROLL;
pub const default_sound_volume: f32 = DEFAULT_SOUND_VOLUME;
pub const default_talk_interval: i32 = DEFAULT_TALK_INTERVAL;
pub const default_max_health: i32 = DEFAULT_MAX_HEALTH;
pub const default_step_height: f64 = DEFAULT_STEP_HEIGHT;
pub const eye_height_fraction: f64 = EYE_HEIGHT_FRACTION;
pub const hurt_resistance_ticks: i32 = HURT_RESISTANCE_TICKS;
pub const death_ticks: i32 = DEATH_TICKS;
pub const default_move_speed: f32 = DEFAULT_MOVE_SPEED;
pub const default_death_max_rotation: f32 = DEFAULT_DEATH_MAX_ROTATION;
