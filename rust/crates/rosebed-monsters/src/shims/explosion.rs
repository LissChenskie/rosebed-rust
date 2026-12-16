//! PORT-STUB: minimal stand-in for `src/game/explosion.zig`.
//!
//! `rosebed-gameplay::explosion` is the real port, but its `detonate` takes
//! that crate's own shim `World`/`Entities`/`Player` types; only the pure
//! blast pitch (and its constants) is re-exported from it here.
//!
//! Keeps the `detonate` entry point and the blast pitch roll (so the RNG
//! stream stays aligned) but carves no blocks, throws no entities and scatters
//! no rubble.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets;
use crate::shims::entities::Entities;
use crate::shims::player::Player;
use crate::shims::world::World;

pub const SHELL_RESOLUTION: usize = 16;
pub const RAY_STEP: f32 = 0.3;
pub const RAY_FALLOFF: f32 = 12.0 / 16.0;
pub const STRENGTH_SPREAD_LOW: f32 = 0.7;
pub const STRENGTH_SPREAD_HIGH: f32 = 0.6;
pub const DAMAGE_RADIUS_SCALE: f32 = 2.0;
pub const DAMAGE_SCALE: f64 = 8.0;
pub const DROP_CHANCE: f32 = 0.3;
pub const FIRE_CHANCE: i32 = 3;
pub const PARTICLE_SPREAD: f64 = 0.5;
pub const PARTICLE_FALLOFF: f64 = 0.1;
pub use rosebed_gameplay::explosion::{
    BLAST_PITCH_SCALE, BLAST_PITCH_SPREAD, BLAST_VOLUME, blast_pitch,
};

pub fn detonate(
    _entities: &mut Entities,
    world_map: &mut World,
    _roster: &mut [Player],
    at: Vec3,
    _size: f32,
    _flaming: bool,
    rand: &mut JavaRandom,
) -> Result<(), ()> {
    world_map.play_sound_effect(
        at,
        assets::sounds::random::EXPLODE,
        BLAST_VOLUME,
        blast_pitch(rand),
    );
    Ok(())
}
