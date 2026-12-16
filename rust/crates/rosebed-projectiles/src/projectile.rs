//! Port of `src/game/entity/projectile.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::math::util::sqrt_f;
use rosebed_core::world::JavaRandom;
use rosebed_entity::entity::Entity;

pub const SPREAD_SCALE: f32 = 0.0075;
pub const DRAG: f32 = 0.99;
pub const WATER_DRAG: f32 = 0.8;
pub const GRAVITY: f32 = 0.03;
pub const ROTATION_SMOOTHING: f32 = 0.2;
pub const TRAIL_BACK: f32 = 0.25;
pub const VOID_FLOOR: f64 = -64.0;

const FLOAT_PI: f64 = std::f32::consts::PI as f64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleTrail {
    pub position: Vec3,
    pub drift: Vec3,
}

/// Rust stand-in for the `anytype` receivers of `projectile.zig`: a
/// projectile is anything embedding an `Entity` base and carrying its own
/// view angles.
pub trait ProjectileBody {
    fn base(&self) -> &Entity;
    fn base_mut(&mut self) -> &mut Entity;
    fn yaw(&self) -> f32;
    fn set_yaw(&mut self, value: f32);
    fn pitch(&self) -> f32;
    fn set_pitch(&mut self, value: f32);
    fn prev_yaw(&self) -> f32;
    fn set_prev_yaw(&mut self, value: f32);
    fn prev_pitch(&self) -> f32;
    fn set_prev_pitch(&mut self, value: f32);
}

pub fn flat_speed(x: f64, z: f64) -> f64 {
    // `sqrtF` narrows to f32; the result widens back to the f64 signature.
    sqrt_f(x * x + z * z) as f64
}

pub fn heading_yaw(x: f64, z: f64) -> f32 {
    (x.atan2(z) * 180.0 / FLOAT_PI) as f32
}

pub fn heading_pitch(y: f64, flat: f64) -> f32 {
    (y.atan2(flat) * 180.0 / FLOAT_PI) as f32
}

pub fn set_heading<B: ProjectileBody>(
    body: &mut B,
    direction: Vec3,
    speed: f32,
    spread: f32,
    rand: &mut JavaRandom,
) {
    let length: f64 =
        sqrt_f(direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
            as f64;

    let mut x = direction.x / length;
    let mut y = direction.y / length;
    let mut z = direction.z / length;

    x += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;
    y += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;
    z += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;

    x *= speed as f64;
    y *= speed as f64;
    z *= speed as f64;

    body.base_mut().motion = Vec3::new(x, y, z);
    let yaw = heading_yaw(x, z);
    let pitch = heading_pitch(y, flat_speed(x, z));
    body.set_yaw(yaw);
    body.set_pitch(pitch);
    body.set_prev_yaw(yaw);
    body.set_prev_pitch(pitch);
}

pub fn smooth_rotation<B: ProjectileBody>(body: &mut B) {
    while body.pitch() - body.prev_pitch() < -180.0 {
        let value = body.prev_pitch() - 360.0;
        body.set_prev_pitch(value);
    }
    while body.pitch() - body.prev_pitch() >= 180.0 {
        let value = body.prev_pitch() + 360.0;
        body.set_prev_pitch(value);
    }
    while body.yaw() - body.prev_yaw() < -180.0 {
        let value = body.prev_yaw() - 360.0;
        body.set_prev_yaw(value);
    }
    while body.yaw() - body.prev_yaw() >= 180.0 {
        let value = body.prev_yaw() + 360.0;
        body.set_prev_yaw(value);
    }
    let pitch = body.prev_pitch() + (body.pitch() - body.prev_pitch()) * ROTATION_SMOOTHING;
    body.set_pitch(pitch);
    let yaw = body.prev_yaw() + (body.yaw() - body.prev_yaw()) * ROTATION_SMOOTHING;
    body.set_yaw(yaw);
}

pub fn bubble_trail<B: ProjectileBody>(body: &B) -> Option<BubbleTrail> {
    if !body.base().in_water {
        return None;
    }
    let base = body.base();
    Some(BubbleTrail {
        position: Vec3::new(
            base.position.x - base.motion.x * TRAIL_BACK as f64,
            base.position.y - base.motion.y * TRAIL_BACK as f64,
            base.position.z - base.motion.z * TRAIL_BACK as f64,
        ),
        drift: base.motion,
    })
}

pub fn fly<B: ProjectileBody>(body: &mut B) -> Option<BubbleTrail> {
    let position = body.base().position;
    let motion = body.base().motion;
    body.base_mut().position = Vec3::new(
        position.x + motion.x,
        position.y + motion.y,
        position.z + motion.z,
    );

    let yaw = heading_yaw(motion.x, motion.z);
    let pitch = heading_pitch(motion.y, flat_speed(motion.x, motion.z));
    body.set_yaw(yaw);
    body.set_pitch(pitch);
    smooth_rotation(body);

    let trail = bubble_trail(body);

    let factor: f64 = if body.base().in_water {
        WATER_DRAG as f64
    } else {
        DRAG as f64
    };
    let motion = body.base().motion;
    body.base_mut().motion = Vec3::new(
        motion.x * factor,
        motion.y * factor - GRAVITY as f64,
        motion.z * factor,
    );

    trail
}
