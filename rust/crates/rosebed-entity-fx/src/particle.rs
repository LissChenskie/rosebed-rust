//! Port of `src/game/entity/Particle.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use rosebed_block::block::Material;
use rosebed_entity::entity::Entity;
use rosebed_item::item::Item;
use rosebed_world::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Digging,
    Smoke,
    Splash,
    Lava,
    Flame,
    Bubble,
    Reddust,
    Slime,
    Heart,
    Portal,
    Explode,
    Note,
    Rain,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub base: Entity,
    pub kind: Kind,
    pub age: i32,
    pub max_age: i32,
    pub scale: f32,
    pub jitter_u: f32,
    pub jitter_v: f32,
    pub tile: u8,
    pub color: [f32; 3],
    pub tint: [u8; 3],
    pub origin: Vec3,
}

pub const SIZE: f64 = 0.2;
pub const GRAVITY: f64 = 0.04;
pub const DRAG: f64 = 0.98;
pub const GROUND_FRICTION: f64 = 0.7;
pub const DIGGING_SHADE: f32 = 0.6;
pub const SMOKE_LIFT: f64 = 0.004;
pub const SMOKE_DRAG: f64 = 0.96;
pub const LAVA_GRAVITY: f64 = 0.03;
pub const LAVA_DRAG: f64 = 0.999;
pub const LAVA_TILE: u8 = 49;
pub const SPLASH_GRAVITY: f64 = 0.04;
pub const FLAME_TILE: u8 = 48;
pub const FLAME_DRAG: f64 = 0.96;
pub const FLAME_DRIFT: f64 = 0.01;
pub const BUBBLE_TILE: u8 = 32;
pub const BUBBLE_SIZE: f64 = 0.02;
pub const BUBBLE_LIFT: f64 = 0.002;
pub const BUBBLE_DRAG: f64 = 0.85;
pub const REDDUST_DRAG: f64 = 0.96;
pub const REDDUST_LAUNCH: f64 = 0.1;
pub const SLIME_TILE: u8 = 1 * 16 + 14;
pub const HEART_TILE: u8 = 5 * 16 + 0;
pub const HEART_DRAG: f64 = 0.86;
pub const HEART_SCALE: f32 = 2.0;
pub const HEART_LIFT: f64 = 0.1;
pub const HEART_AGE: i32 = 16;
pub const NOTE_TILE: u8 = 4 * 16 + 0;
pub const NOTE_DRAG: f64 = 0.66;
pub const NOTE_SCALE: f32 = 2.0;
pub const NOTE_LIFT: f64 = 0.2;
pub const NOTE_AGE: i32 = 6;
pub const RAIN_TILE: u8 = 19;
pub const RAIN_TILE_SPREAD: i32 = 4;
pub const RAIN_GRAVITY: f64 = 0.06;
pub const RAIN_DRAG: f64 = 0.98;
pub const RAIN_SIZE: f64 = 0.01;
pub const RAIN_GROUND_FRICTION: f64 = 0.7;
pub const EXPLODE_JITTER: f64 = 0.05;
pub const EXPLODE_LIFT: f64 = 0.004;
pub const EXPLODE_DRAG: f64 = 0.9;
pub const PORTAL_MIN_AGE: i32 = 40;
pub const PORTAL_AGE_SPREAD: i32 = 10;
pub const PORTAL_TILES: i32 = 8;

fn spawn_base(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut base = Entity::init(position, SIZE, SIZE);
    base.triggers_walking = false;

    let mut motion = Vec3::new(
        drift.x + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
        drift.y + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
        drift.z + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
    );
    let speed = (rand.next_double() + rand.next_double() + 1.0) * 0.15;
    let length = (motion.x * motion.x + motion.y * motion.y + motion.z * motion.z).sqrt();
    if length > 0.0 {
        motion.x = motion.x / length * speed * 0.4;
        motion.y = motion.y / length * speed * 0.4 + 0.1;
        motion.z = motion.z / length * speed * 0.4;
    }
    base.motion = motion;

    let jitter_u = rand.next_float() * 3.0;
    let jitter_v = rand.next_float() * 3.0;
    let spread = rand.next_float();

    let max_age = (4.0f32 / (rand.next_float() * 0.9 + 0.1)) as i32;
    let scale = (spread * 0.5 + 0.5) * 2.0;

    Particle {
        base,
        kind: Kind::Digging,
        age: 0,
        max_age,
        scale,
        jitter_u,
        jitter_v,
        tile: 0,
        color: [1.0, 1.0, 1.0],
        tint: [255, 255, 255],
        origin: Vec3::ZERO,
    }
}

pub fn spawn(position: Vec3, drift: Vec3, tile: u8, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, drift, rand);
    particle.scale /= 2.0;
    particle.tile = tile;
    particle.color = [DIGGING_SHADE, DIGGING_SHADE, DIGGING_SHADE];
    particle
}

pub const LARGE_SMOKE_SCALE: f32 = 2.5;

pub fn spawn_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    spawn_smoke_scaled(position, drift, rand, 1.0)
}

pub fn spawn_large_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    spawn_smoke_scaled(position, drift, rand, LARGE_SMOKE_SCALE)
}

fn spawn_smoke_scaled(position: Vec3, drift: Vec3, rand: &mut JavaRandom, scale: f32) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Smoke;
    particle.base.motion = Vec3::new(
        particle.base.motion.x * 0.1 + drift.x,
        particle.base.motion.y * 0.1 + drift.y,
        particle.base.motion.z * 0.1 + drift.z,
    );
    let shade = rand.next_float() * 0.3;
    particle.color = [shade, shade, shade];
    particle.scale *= 12.0 / 16.0;
    particle.scale *= scale;

    let base_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle.max_age = (base_age as f32 * scale) as i32;

    particle.tile = 7;
    particle
}

pub fn spawn_splash(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Splash;
    particle.base.motion.x *= 0.3;
    particle.base.motion.y = rand.next_float() as f64 * 0.2 + 0.1;
    particle.base.motion.z *= 0.3;
    particle.tile = (20 + rand.next_int_bound(4)) as u8;
    particle.base.width = 0.01;
    particle.base.height = 0.01;
    particle.max_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    if drift.y == 0.0 && (drift.x != 0.0 || drift.z != 0.0) {
        particle.base.motion = Vec3::new(drift.x, 0.1, drift.z);
    }
    particle
}

pub fn spawn_lava(position: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Lava;
    particle.base.motion.x *= 0.8;
    particle.base.motion.y = rand.next_float() as f64 * 0.4 + 0.05;
    particle.base.motion.z *= 0.8;
    particle.scale *= rand.next_float() * 2.0 + 0.2;
    particle.max_age = (16.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle.tile = LAVA_TILE;
    particle
}

pub fn spawn_flame(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, drift, rand);
    particle.kind = Kind::Flame;
    particle.base.motion = Vec3::new(
        particle.base.motion.x * FLAME_DRIFT + drift.x,
        particle.base.motion.y * FLAME_DRIFT + drift.y,
        particle.base.motion.z * FLAME_DRIFT + drift.z,
    );
    particle.color = [1.0, 1.0, 1.0];
    particle.max_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32 + 4;
    particle.tile = FLAME_TILE;
    particle
}

pub fn spawn_bubble(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, drift, rand);
    particle.kind = Kind::Bubble;
    particle.tile = BUBBLE_TILE;
    particle.base.width = BUBBLE_SIZE;
    particle.base.height = BUBBLE_SIZE;
    particle.scale *= rand.next_float() * 0.6 + 0.2;
    particle.base.motion = Vec3::new(
        drift.x * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
        drift.y * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
        drift.z * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
    );
    particle.max_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle
}

pub fn spawn_reddust(position: Vec3, color: [f32; 3], rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Reddust;
    particle.base.motion.x *= REDDUST_LAUNCH;
    particle.base.motion.y *= REDDUST_LAUNCH;
    particle.base.motion.z *= REDDUST_LAUNCH;

    let red = if color[0] == 0.0 { 1.0 } else { color[0] };
    let shade = rand.next_float() * 0.4 + 0.6;
    particle.color = [
        (rand.next_float() * 0.2 + 0.8) * red * shade,
        (rand.next_float() * 0.2 + 0.8) * color[1] * shade,
        (rand.next_float() * 0.2 + 0.8) * color[2] * shade,
    ];
    particle.scale *= 12.0 / 16.0;
    particle.max_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle.tile = 7;
    particle
}

pub fn spawn_heart(position: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Heart;
    particle.base.motion = Vec3::new(
        particle.base.motion.x * 0.01,
        particle.base.motion.y * 0.01 + HEART_LIFT,
        particle.base.motion.z * 0.01,
    );
    particle.scale *= 12.0 / 16.0 * HEART_SCALE;
    particle.max_age = HEART_AGE;
    particle.tile = HEART_TILE;
    particle
}

pub fn spawn_note(position: Vec3, tone: f32, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Note;
    particle.base.motion = Vec3::new(
        particle.base.motion.x * 0.01,
        particle.base.motion.y * 0.01 + NOTE_LIFT,
        particle.base.motion.z * 0.01,
    );
    particle.color = [
        util::sin(tone * std::f32::consts::TAU) * 0.65 + 0.35,
        util::sin((tone + 1.0 / 3.0) * std::f32::consts::TAU) * 0.65 + 0.35,
        util::sin((tone + 2.0 / 3.0) * std::f32::consts::TAU) * 0.65 + 0.35,
    ];
    particle.scale *= 12.0 / 16.0 * NOTE_SCALE;
    particle.max_age = NOTE_AGE;
    particle.tile = NOTE_TILE;
    particle
}

pub fn spawn_rain(position: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Rain;
    particle.base.width = RAIN_SIZE;
    particle.base.height = RAIN_SIZE;
    particle.base.motion = Vec3::new(
        particle.base.motion.x * 0.3,
        rand.next_float() as f64 * 0.2 + 0.1,
        particle.base.motion.z * 0.3,
    );
    particle.color = [1.0, 1.0, 1.0];
    particle.tile = RAIN_TILE + rand.next_int_bound(RAIN_TILE_SPREAD) as u8;
    particle.max_age = (8.0f64 / (rand.next_double() * 0.8 + 0.2)) as i32;
    particle
}

pub fn spawn_slime(position: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Slime;
    particle.scale /= 2.0;
    particle.tile = SLIME_TILE;
    particle
}

pub fn spawn_item_poof(position: Vec3, item: Item, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Slime;
    particle.scale /= 2.0;
    particle.tile = item.icon_tile(0).unwrap_or(0);
    particle
}

pub fn spawn_explode(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, Vec3::ZERO, rand);
    particle.kind = Kind::Explode;
    particle.base.motion = Vec3::new(
        drift.x + (rand.next_double() * 2.0 - 1.0) * EXPLODE_JITTER,
        drift.y + (rand.next_double() * 2.0 - 1.0) * EXPLODE_JITTER,
        drift.z + (rand.next_double() * 2.0 - 1.0) * EXPLODE_JITTER,
    );

    let shade = rand.next_float() * 0.3 + 0.7;
    particle.color = [shade, shade, shade];
    particle.scale = rand.next_float() * rand.next_float() * 6.0 + 1.0;
    particle.max_age = (16.0f64 / (rand.next_float() as f64 * 0.8 + 0.2)) as i32 + 2;
    particle.tile = 7;
    particle
}

impl Particle {
    pub fn slowed_by(self, factor: f32) -> Particle {
        let mut slowed = self.clone();
        slowed.base.motion.x *= factor as f64;
        slowed.base.motion.y = (slowed.base.motion.y - 0.1) * factor as f64 + 0.1;
        slowed.base.motion.z *= factor as f64;
        slowed
    }

    pub fn scaled_by(self, factor: f32) -> Particle {
        let mut smaller = self.clone();
        smaller.base.width = SIZE * factor as f64;
        smaller.base.height = SIZE * factor as f64;
        smaller.scale *= factor;
        smaller
    }
}

pub fn spawn_portal(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
    let mut particle = spawn_base(position, drift, rand);
    particle.kind = Kind::Portal;
    particle.base.motion = drift;
    particle.origin = position;

    let shade = rand.next_float() * 0.6 + 0.4;
    particle.scale = rand.next_float() * 0.2 + 0.5;
    particle.color = [shade * 0.9, shade * 0.3, shade];
    particle.max_age = rand.next_int_bound(PORTAL_AGE_SPREAD) + PORTAL_MIN_AGE;
    particle.tile = rand.next_int_bound(PORTAL_TILES) as u8;
    particle
}

impl Particle {
    pub fn tick(&mut self, world_map: &World, rand: &mut JavaRandom) {
    self.base.begin_tick();
    self.age += 1;

    match self.kind {
        Kind::Digging | Kind::Slime => {
            self.base.motion.y -= GRAVITY;
            self.base.r#move(world_map);
            self.apply_drag(DRAG);
            self.apply_ground_friction();
        }
        Kind::Smoke => {
            if self.age < self.max_age {
                self.tile = (7 - self.age * 8 / self.max_age) as u8;
            }
            self.base.motion.y += SMOKE_LIFT;
            self.base.r#move(world_map);
            if self.base.position.y == self.base.prev_position.y {
                self.base.motion.x *= 1.1;
                self.base.motion.z *= 1.1;
            }
            self.apply_drag(SMOKE_DRAG);
            self.apply_ground_friction();
        }
        Kind::Splash => {
            self.base.motion.y -= SPLASH_GRAVITY;
            self.base.r#move(world_map);
            self.apply_drag(DRAG);
            if self.base.on_ground {
                if rand.next_double() < 0.5 {
                    self.expire();
                }
                self.base.motion.x *= GROUND_FRICTION;
                self.base.motion.z *= GROUND_FRICTION;
            }
            let block = world_map.get_block(BlockPos::new(
                util::floor_double(self.base.position.x),
                util::floor_double(self.base.position.y),
                util::floor_double(self.base.position.z),
            ));
            if block.material().is_liquid() || block.is_solid() {
                self.expire();
            }
        }
        Kind::Lava => {
            self.base.motion.y -= LAVA_GRAVITY;
            self.base.r#move(world_map);
            self.apply_drag(LAVA_DRAG);
            self.apply_ground_friction();
        }
        Kind::Flame => {
            self.base.position.x += self.base.motion.x;
            self.base.position.y += self.base.motion.y;
            self.base.position.z += self.base.motion.z;
            self.apply_drag(FLAME_DRAG);
        }
        Kind::Reddust => {
            if self.age < self.max_age {
                self.tile = (7 - self.age * 8 / self.max_age) as u8;
            }
            self.base.r#move(world_map);
            if self.base.position.y == self.base.prev_position.y {
                self.base.motion.x *= 1.1;
                self.base.motion.z *= 1.1;
            }
            self.apply_drag(REDDUST_DRAG);
            self.apply_ground_friction();
        }
        Kind::Heart => {
            self.base.r#move(world_map);
            if self.base.position.y == self.base.prev_position.y {
                self.base.motion.x *= 1.1;
                self.base.motion.z *= 1.1;
            }
            self.apply_drag(HEART_DRAG);
            self.apply_ground_friction();
        }
        Kind::Rain => {
            self.base.motion.y -= RAIN_GRAVITY;
            self.base.r#move(world_map);
            self.apply_drag(RAIN_DRAG);
            if self.base.on_ground {
                if rand.next_double() < 0.5 {
                    self.age = self.max_age;
                }
                self.base.motion.x *= RAIN_GROUND_FRICTION;
                self.base.motion.z *= RAIN_GROUND_FRICTION;
            }
        }
        Kind::Note => {
            self.base.r#move(world_map);
            if self.base.position.y == self.base.prev_position.y {
                self.base.motion.x *= 1.1;
                self.base.motion.z *= 1.1;
            }
            self.apply_drag(NOTE_DRAG);
            self.apply_ground_friction();
        }
        Kind::Portal => {
            let lifetime: f32 = self.max_age as f32;
            let elapsed: f32 = (self.age - 1) as f32;
            let progress = elapsed / lifetime;
            let eased = 1.0 - (-progress + progress * progress * 2.0);
            self.base.position = Vec3::new(
                self.origin.x + self.base.motion.x * eased as f64,
                self.origin.y + self.base.motion.y * eased as f64 + (1.0 - progress) as f64,
                self.origin.z + self.base.motion.z * eased as f64,
            );
        }
        Kind::Explode => {
            if self.age < self.max_age {
                self.tile = (7 - self.age * 8 / self.max_age) as u8;
            }
            self.base.motion.y += EXPLODE_LIFT;
            self.base.r#move(world_map);
            self.apply_drag(EXPLODE_DRAG);
            self.apply_ground_friction();
        }
        Kind::Bubble => {
            self.base.motion.y += BUBBLE_LIFT;
            self.base.r#move(world_map);
            self.apply_drag(BUBBLE_DRAG);
            let block = world_map.get_block(BlockPos::new(
                util::floor_double(self.base.position.x),
                util::floor_double(self.base.position.y),
                util::floor_double(self.base.position.z),
            ));
            if block.material() != Material::Water {
                self.expire();
            }
        }
    }
}

fn apply_drag(&mut self, factor: f64) {
    self.base.motion.x *= factor;
    self.base.motion.y *= factor;
    self.base.motion.z *= factor;
}

fn apply_ground_friction(&mut self) {
    if self.base.on_ground {
        self.base.motion.x *= GROUND_FRICTION;
        self.base.motion.z *= GROUND_FRICTION;
    }
}

pub fn expire(&mut self) {
    self.age = self.max_age + 1;
}

pub fn is_expired(&self) -> bool {
    self.age > self.max_age
}

pub fn life_progress(&self, partial_ticks: f32) -> f32 {
    (self.age as f32 + partial_ticks) / self.max_age as f32
}

pub fn half_size(&self, partial_ticks: f32) -> f32 {
    let factor: f32 = match self.kind {
        Kind::Digging | Kind::Splash | Kind::Bubble | Kind::Slime | Kind::Explode | Kind::Rain => {
            1.0
        }
        Kind::Smoke | Kind::Reddust | Kind::Heart | Kind::Note => {
            (self.life_progress(partial_ticks) * 32.0).clamp(0.0, 1.0)
        }
        Kind::Lava => {
            let progress = self.life_progress(partial_ticks);
            (1.0 - progress * progress).max(0.0f32)
        }
        Kind::Flame => {
            let progress = self.life_progress(partial_ticks);
            1.0 - progress * progress * 0.5
        }
        Kind::Portal => {
            let remaining = 1.0 - self.life_progress(partial_ticks);
            1.0 - remaining * remaining
        }
    };
    0.1 * self.scale * factor
}

pub fn brightness(&self, ambient: f32, partial_ticks: f32) -> f32 {
    match self.kind {
        Kind::Lava => 1.0,
        Kind::Flame => {
            let progress = self.life_progress(partial_ticks).clamp(0.0, 1.0);
            ambient * progress + (1.0 - progress)
        }
        Kind::Portal => {
            let mut faded = self.age as f32 / self.max_age as f32;
            faded *= faded;
            faded *= faded;
            ambient * (1.0 - faded) + faded
        }
        _ => ambient,
    }
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block;

    use crate::test_support::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn approx_f32(expected: f32, actual: f32, eps: f32) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_large_puff_is_two_and_a_half_times_the_size_of_an_ordinary_one() {
        let mut small_rand = JavaRandom::new(4);
        let mut large_rand = JavaRandom::new(4);

        let small = spawn_smoke(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut small_rand);
        let large = spawn_large_smoke(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut large_rand);

        assert_eq!(Kind::Smoke, large.kind);
        assert_eq!(small.tile, large.tile);
        assert_eq!(small.color, large.color);
        approx_f32(small.scale * LARGE_SMOKE_SCALE, large.scale, 1.0e-6);
        assert!(large.max_age > small.max_age);
    }

    #[test]
    fn the_large_puffs_lifetime_is_truncated_twice_the_way_entity_smoke_fx_does_it() {
        for seed in 0..64u32 {
            let mut a = JavaRandom::new(seed as i64);
            let mut b = JavaRandom::new(seed as i64);
            let small = spawn_smoke(Vec3::ZERO, Vec3::ZERO, &mut a);
            let large = spawn_large_smoke(Vec3::ZERO, Vec3::ZERO, &mut b);

            let scaled_after: i32 = (small.max_age as f32 * LARGE_SMOKE_SCALE) as i32;
            assert_eq!(scaled_after, large.max_age);
        }

        let raw: f32 = 3.9;
        let cut_first: i32 = ((raw as i32) as f32 * LARGE_SMOKE_SCALE) as i32;
        let scaled_first: i32 = (raw * LARGE_SMOKE_SCALE) as i32;
        assert_eq!(7, cut_first);
        assert_eq!(9, scaled_first);
    }

    #[test]
    fn a_particle_expires_once_it_outlives_its_maximum_age() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(7);
        let mut particle = spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);
        assert!(!particle.is_expired());

        for _ in 0..particle.max_age + 1 {
            particle.tick(&world_map, &mut rand);
        }
        assert!(particle.is_expired());
    }

    #[test]
    fn gravity_pulls_a_particle_down_over_time() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(3);
        let mut particle = spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);
        let started = particle.base.position.y;
        for _ in 0..20 {
            particle.tick(&world_map, &mut rand);
        }
        assert!(particle.base.position.y < started);
    }

    #[test]
    fn smoke_drifts_upward_darkens_and_steps_through_its_tile_strip() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(2);
        let mut particle = spawn_smoke(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        assert_eq!(Kind::Smoke, particle.kind);
        assert!(particle.color[0] <= 0.3);
        assert_eq!(7, particle.tile);

        let started = particle.base.position.y;
        let mut last_tile: u8 = 7;
        while !particle.is_expired() {
            particle.tick(&world_map, &mut rand);
            assert!(particle.tile <= last_tile);
            last_tile = particle.tile;
        }
        assert_eq!(0, last_tile);
        assert!(particle.base.position.y > started);
    }

    #[test]
    fn an_explosion_puff_is_pale_outlives_smoke_and_steps_through_the_same_tile_strip() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(9);
        let mut particle = spawn_explode(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        assert_eq!(Kind::Explode, particle.kind);
        assert!(particle.color[0] >= 0.7 && particle.color[0] <= 1.0);
        assert!(particle.scale >= 1.0 && particle.scale <= 7.0);
        assert!(particle.max_age >= 18 && particle.max_age <= 82);
        assert_eq!(7, particle.tile);

        let mut last_tile: u8 = 7;
        while !particle.is_expired() {
            particle.tick(&world_map, &mut rand);
            assert!(particle.tile <= last_tile);
            last_tile = particle.tile;
        }
        assert_eq!(0, last_tile);
    }

    #[test]
    fn an_explosion_puff_drifts_the_way_the_blast_threw_it() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(3);
        let mut particle = spawn_explode(Vec3::new(8.0, 40.0, 8.0), Vec3::new(0.5, 0.0, 0.0), &mut rand);

        assert!(particle.base.motion.x > 0.5 - EXPLODE_JITTER);
        assert!(particle.base.motion.x < 0.5 + EXPLODE_JITTER);

        let started = particle.base.position.x;
        for _ in 0..5 {
            particle.tick(&world_map, &mut rand);
        }
        assert!(particle.base.position.x > started);
    }

    #[test]
    fn a_splash_droplet_picks_a_rain_tile_and_dies_when_it_lands_in_water() {
        let mut world_map = flat_world(1);

        let mut rand = JavaRandom::new(5);
        let mut particle = spawn_splash(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        assert_eq!(Kind::Splash, particle.kind);
        assert!(particle.tile >= 20 && particle.tile <= 23);
        assert!(particle.base.motion.y >= 0.1 && particle.base.motion.y < 0.3);

        particle.base.position = Vec3::new(8.5, 4.5, 8.5);
        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 4, 8, Block::stationary_water);
        particle.tick(&world_map, &mut rand);
        assert!(particle.is_expired());
    }

    #[test]
    fn a_bubble_rises_through_water_and_pops_as_soon_as_it_leaves_it() {
        let mut world_map = flat_world(4);

        {
            let chunk = world_map.get_chunk_mut(0, 0).unwrap();
            for y in 5..9u32 {
                chunk.set_block(8, y, 8, Block::stationary_water);
            }
        }

        let mut rand = JavaRandom::new(5);
        let mut bubble = spawn_bubble(Vec3::new(8.5, 5.5, 8.5), Vec3::ZERO, &mut rand);
        bubble.base.motion = Vec3::ZERO;

        let started = bubble.base.position.y;
        bubble.tick(&world_map, &mut rand);
        assert!(bubble.base.position.y > started);
        assert!(!bubble.is_expired());

        bubble.base.position = Vec3::new(8.5, 9.5, 8.5);
        bubble.tick(&world_map, &mut rand);
        assert!(bubble.is_expired());
    }

    #[test]
    fn a_lava_ember_pops_upward_glows_at_full_brightness_and_shrinks_away() {
        let mut rand = JavaRandom::new(9);
        let mut particle = spawn_lava(Vec3::new(8.0, 40.0, 8.0), &mut rand);

        assert_eq!(Kind::Lava, particle.kind);
        assert_eq!(LAVA_TILE, particle.tile);
        assert_eq!(1.0, particle.brightness(0.2, 0.0));
        assert!(particle.base.motion.y >= 0.05 && particle.base.motion.y < 0.45);

        let fresh = particle.half_size(0.0);
        particle.age = particle.max_age;
        assert!(particle.half_size(0.0) < fresh);
    }

    #[test]
    fn a_flame_ignores_gravity_and_drifts_through_blocks_instead_of_landing() {
        let world_map = flat_world(12);

        let mut rand = JavaRandom::new(6);
        let mut particle = spawn_flame(
            Vec3::new(8.5, 12.5, 8.5),
            Vec3::new(0.0, -0.5, 0.0),
            &mut rand,
        );
        let started = particle.base.position.y;

        for _ in 0..4 {
            particle.tick(&world_map, &mut rand);
        }

        assert!(particle.base.position.y < started);
        assert!(particle.base.position.y < 12.0);
        assert!(!particle.base.on_ground);
    }

    #[test]
    fn a_flame_shrinks_by_half_over_its_life_and_fades_from_full_bright_to_ambient() {
        let mut rand = JavaRandom::new(8);
        let mut particle = spawn_flame(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        let fresh = particle.half_size(0.0);
        approx(1.0, particle.brightness(0.2, 0.0) as f64, 1.0e-6);

        particle.age = particle.max_age;
        approx((fresh * 0.5) as f64, particle.half_size(0.0) as f64, 1.0e-6);
        approx(0.2, particle.brightness(0.2, 0.0) as f64, 1.0e-6);
    }

    #[test]
    fn reddust_takes_the_colour_it_is_handed_dimmed_by_a_random_shade() {
        let mut rand = JavaRandom::new(3);
        for _ in 0..200 {
            let particle = spawn_reddust(Vec3::new(8.0, 40.0, 8.0), [1.0, 0.0, 0.0], &mut rand);
            assert_eq!(Kind::Reddust, particle.kind);
            assert_eq!(7, particle.tile);
            assert!(particle.color[0] >= 0.48 && particle.color[0] <= 1.0);
            assert_eq!(0.0, particle.color[1]);
            assert_eq!(0.0, particle.color[2]);
        }
    }

    #[test]
    fn reddust_keeps_a_tenth_of_its_launch_speed_and_never_falls_under_gravity() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(11);
        let dust = spawn_reddust(Vec3::new(8.0, 40.0, 8.0), [1.0, 0.0, 0.0], &mut rand);
        rand = JavaRandom::new(11);
        let shard = spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);

        approx(
            shard.base.motion.x * REDDUST_LAUNCH,
            dust.base.motion.x,
            1.0e-12,
        );

        let mut falling = dust;
        let started = falling.base.motion.y;
        falling.tick(&world_map, &mut rand);
        assert!(falling.base.motion.y > started - GRAVITY);
    }

    #[test]
    fn reddust_steps_down_its_tile_strip_and_shrinks_away_like_smoke() {
        let world_map = World::init();

        let mut rand = JavaRandom::new(2);
        let mut particle = spawn_reddust(Vec3::new(8.0, 40.0, 8.0), [1.0, 0.0, 0.0], &mut rand);

        let mut last_tile: u8 = 7;
        while !particle.is_expired() {
            particle.tick(&world_map, &mut rand);
            assert!(particle.tile <= last_tile);
            last_tile = particle.tile;
        }
        assert_eq!(0, last_tile);
    }

    #[test]
    fn a_portal_particle_drifts_exactly_where_it_was_aimed_and_outlives_the_others() {
        let mut rand = JavaRandom::new(4);
        let drift = Vec3::new(0.25, -0.1, 1.5);
        let particle = spawn_portal(Vec3::new(8.5, 64.0, 8.5), drift, &mut rand);

        assert_eq!(Kind::Portal, particle.kind);
        approx(drift.x, particle.base.motion.x, 1.0e-9);
        approx(drift.y, particle.base.motion.y, 1.0e-9);
        approx(drift.z, particle.base.motion.z, 1.0e-9);
        approx(8.5, particle.origin.x, 1.0e-9);

        assert!(particle.max_age >= PORTAL_MIN_AGE);
        assert!(particle.max_age < PORTAL_MIN_AGE + PORTAL_AGE_SPREAD);
        assert!((particle.tile as i32) < PORTAL_TILES);
        assert!(particle.scale >= 0.5 && particle.scale <= 0.7);
    }

    #[test]
    fn a_portal_particle_rides_its_own_curve_home_instead_of_falling() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(4);
        let mut particle = spawn_portal(
            Vec3::new(8.5, 64.0, 8.5),
            Vec3::new(0.0, 0.0, 2.0),
            &mut rand,
        );

        particle.tick(&w, &mut rand);
        approx(10.5, particle.base.position.z, 1.0e-6);
        approx(65.0, particle.base.position.y, 1.0e-6);

        let mut peak = particle.base.position.z;
        while !particle.is_expired() {
            particle.tick(&w, &mut rand);
            peak = peak.max(particle.base.position.z);
        }

        assert!(peak > 10.5);
        approx(8.5, particle.base.position.x, 1.0e-6);
        approx(8.5, particle.base.position.z, 0.25);
        approx(64.0, particle.base.position.y, 0.25);
    }

    #[test]
    fn a_portal_particle_swells_from_nothing_and_burns_to_full_brightness() {
        let mut rand = JavaRandom::new(4);
        let mut particle = spawn_portal(Vec3::ZERO, Vec3::ZERO, &mut rand);

        approx(0.0, particle.half_size(0.0) as f64, 1.0e-6);
        assert!(particle.half_size(0.0) < particle.half_size(1.0));

        approx(0.1, particle.brightness(0.1, 0.0) as f64, 1.0e-6);
        particle.age = particle.max_age;
        approx(1.0, particle.brightness(0.1, 0.0) as f64, 1.0e-6);
    }
}
