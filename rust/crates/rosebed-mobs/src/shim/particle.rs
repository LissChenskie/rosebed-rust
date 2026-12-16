//! PORT-STUB: minimal stand-in for `src/game/entity/Particle.zig`.
//!
//! Only the three constructors `mob_spawner.zig` calls are kept. They consume
//! a few random draws like the originals so later draws stay plausible, but
//! the full particle physics is not ported.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Digging,
    Smoke,
    Flame,
    Explode,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub kind: Kind,
    pub position: Vec3,
    pub motion: Vec3,
    pub max_age: i32,
}

fn spawn_base(position: Vec3, rand: &mut JavaRandom) -> Particle {
    let drift = Vec3::new(
        (rand.next_gaussian()) * 0.4,
        (rand.next_gaussian()) * 0.4,
        (rand.next_gaussian()) * 0.4,
    );
    Particle {
        kind: Kind::Digging,
        position,
        motion: drift,
        max_age: 4,
    }
}

pub fn spawn_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, rand);
    particle.kind = Kind::Smoke;
    particle.motion = Vec3::new(
        particle.motion.x * 0.1 + drift.x,
        particle.motion.y * 0.1 + drift.y,
        particle.motion.z * 0.1 + drift.z,
    );
    let _shade = rand.next_float() * 0.3;
    let base_age: i32 = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle.max_age = base_age;
    particle
}

pub fn spawn_flame(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, rand);
    particle.kind = Kind::Flame;
    particle.motion = Vec3::new(
        particle.motion.x * 0.98 + drift.x,
        particle.motion.y * 0.98 + drift.y,
        particle.motion.z * 0.98 + drift.z,
    );
    particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32 + 4;
    particle
}

pub fn spawn_explode(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, rand);
    particle.kind = Kind::Explode;
    particle.motion = Vec3::new(
        drift.x + (rand.next_double() * 2.0 - 1.0) * 0.2,
        drift.y + (rand.next_double() * 2.0 - 1.0) * 0.2,
        drift.z + (rand.next_double() * 2.0 - 1.0) * 0.2,
    );
    let _shade = rand.next_float() * 0.3 + 0.7;
    let _scale = rand.next_float() * rand.next_float() * 6.0 + 1.0;
    particle.max_age = (16.0 / (rand.next_float() as f64 * 0.8 + 0.2)) as i32 + 2;
    particle
}
