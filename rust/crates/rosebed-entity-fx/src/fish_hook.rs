//! Port of `src/game/entity/FishHook.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use rosebed_block::block::{Block, Material};
use rosebed_entity::entity::{Entity, Id, NO_ID};
use rosebed_game_physics::physics;
use rosebed_player::player::Player;
use rosebed_world::world::World;

use crate::shims::assets;

pub const LINE_SEGMENTS: usize = 16;
pub const LINE_LIFT: f64 = 0.25;

const ROD_TIP_OFFSET: Vec3 = Vec3::new(-0.5, 0.03, 0.8);
const THIRD_PERSON_SIDE: f64 = 0.35;
const THIRD_PERSON_REACH: f64 = 0.85;
const THIRD_PERSON_DROP: f64 = 0.45;
const SWING_YAW_SCALE: f32 = 0.5;
const SWING_PITCH_SCALE: f32 = 0.7;

fn rotate_around_x(v: Vec3, angle: f32) -> Vec3 {
    let c = util::cos(angle) as f64;
    let s = util::sin(angle) as f64;
    Vec3::new(v.x, v.y * c + v.z * s, v.z * c - v.y * s)
}

fn rotate_around_y(v: Vec3, angle: f32) -> Vec3 {
    let c = util::cos(angle) as f64;
    let s = util::sin(angle) as f64;
    Vec3::new(v.x * c + v.z * s, v.y, v.z * c - v.x * s)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angler {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub body_yaw: f32,
    pub swing: f32,
    pub third_person: bool,
}

pub fn rod_tip(angler: Angler) -> Vec3 {
    // `std.math.pi / 180.0` is comptime; each use is rounded to f32.
    let degrees: f32 = (std::f64::consts::PI / 180.0) as f32;

    if angler.third_person {
        let body = angler.body_yaw * degrees;
        let sin_body = util::sin(body) as f64;
        let cos_body = util::cos(body) as f64;
        return Vec3::new(
            angler.eye.x - cos_body * THIRD_PERSON_SIDE - sin_body * THIRD_PERSON_REACH,
            angler.eye.y - THIRD_PERSON_DROP,
            angler.eye.z - sin_body * THIRD_PERSON_SIDE + cos_body * THIRD_PERSON_REACH,
        );
    }

    let swing_bend: f32 = util::sin(util::sqrt_f(angler.swing as f64) * std::f32::consts::PI);
    let mut offset = rotate_around_x(ROD_TIP_OFFSET, -angler.pitch * degrees);
    offset = rotate_around_y(offset, -angler.yaw * degrees);
    offset = rotate_around_y(offset, swing_bend * SWING_YAW_SCALE);
    offset = rotate_around_x(offset, -swing_bend * SWING_PITCH_SCALE);

    Vec3::new(
        angler.eye.x + offset.x,
        angler.eye.y + offset.y,
        angler.eye.z + offset.z,
    )
}

impl FishHook {
    pub fn line_point(&self, tip: Vec3, step: usize, partial_ticks: f32) -> Vec3 {
        let at = self.base.render_position(partial_ticks);
        let from = Vec3::new(at.x, at.y + LINE_LIFT, at.z);
        let run = Vec3::new(tip.x - from.x, tip.y - from.y, tip.z - from.z);

        let t: f64 = step as f64 / LINE_SEGMENTS as f64;
        Vec3::new(
            at.x + run.x * t,
            at.y + run.y * (t * t + t) * 0.5 + LINE_LIFT,
            at.z + run.z * t,
        )
    }
}

#[derive(Clone, Debug)]
pub struct FishHook {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub angler: Id,
    pub tile: [i32; 3],
    pub in_tile: Block,
    pub in_ground: bool,
    pub shake: i32,
    pub ticks_in_ground: i32,
    pub ticks_in_air: i32,
    pub ticks_catchable: i32,
    pub dead: bool,
}

impl Default for FishHook {
    fn default() -> FishHook {
        FishHook {
            base: Entity::init(Vec3::ZERO, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            angler: NO_ID,
            tile: [-1, -1, -1],
            in_tile: Block::air,
            in_ground: false,
            shake: 0,
            ticks_in_ground: 0,
            ticks_in_air: 0,
            ticks_catchable: 0,
            dead: false,
        }
    }
}

pub const SIZE: f64 = 0.25;
pub const CAST_SPEED: f32 = 0.4;
pub const CAST_SPREAD: f32 = 1.0;
pub const LAUNCH_SCALE: f32 = 1.5;
pub const OWNER_GRACE_TICKS: i32 = 5;
pub const STUCK_LIFETIME: i32 = 1200;
pub const REEL_RANGE_SQUARED: f64 = 1024.0;
pub const BUOYANCY_SLICES: usize = 5;
pub const BITE_CHANCE: i32 = 500;

const HAND_OFFSET: f32 = 0.16;
const HAND_DROP: f64 = 0.1;
const EYE_HEIGHT: f64 = 1.62;
const DRAG: f64 = 0.92;
const GROUND_DRAG: f64 = 0.5;
const WATER_DRAG: f64 = 0.9;
const WATER_SINK: f64 = 0.8;
const BUOYANCY: f64 = 0.04;
const BITE_DIP: f64 = 0.2;
const BITE_SPLASH_VOLUME: f32 = 0.25;
const TURN_SMOOTHING: f32 = 0.2;
const REEL_PULL: f64 = 0.1;
const REEL_LIFT: f64 = 0.08;

pub fn cast_by(player: &Player, rand: &mut JavaRandom) -> FishHook {
    let yaw_radians = player.yaw / 180.0 * std::f32::consts::PI;
    let pitch_radians = player.pitch / 180.0 * std::f32::consts::PI;

    let position = Vec3::new(
        player.base.position.x - (util::cos(yaw_radians) * HAND_OFFSET) as f64,
        player.base.position.y + EYE_HEIGHT - player.y_size - HAND_DROP,
        player.base.position.z - (util::sin(yaw_radians) * HAND_OFFSET) as f64,
    );

    let mut hook = FishHook {
        base: Entity::init(position, SIZE, SIZE),
        angler: player.base.id,
        yaw: player.yaw,
        pitch: player.pitch,
        prev_yaw: player.yaw,
        prev_pitch: player.pitch,
        ..FishHook::default()
    };

    let heading = Vec3::new(
        (-util::sin(yaw_radians) * util::cos(pitch_radians) * CAST_SPEED) as f64,
        (-util::sin(pitch_radians) * CAST_SPEED) as f64,
        (util::cos(yaw_radians) * util::cos(pitch_radians) * CAST_SPEED) as f64,
    );
    hook.set_heading(heading, LAUNCH_SCALE, CAST_SPREAD, rand);
    hook
}

impl FishHook {
    fn set_heading(&mut self, direction: Vec3, speed: f32, spread: f32, rand: &mut JavaRandom) {
    let length = util::sqrt_f(
        direction.x * direction.x + direction.y * direction.y + direction.z * direction.z,
    ) as f64;

    let mut x = direction.x / length;
    let mut y = direction.y / length;
    let mut z = direction.z / length;

    x += rand.next_gaussian() * 0.0075 * spread as f64;
    y += rand.next_gaussian() * 0.0075 * spread as f64;
    z += rand.next_gaussian() * 0.0075 * spread as f64;

    x *= speed as f64;
    y *= speed as f64;
    z *= speed as f64;

    self.base.motion = Vec3::new(x, y, z);
    let flat = util::sqrt_f(x * x + z * z);
    self.yaw = (x.atan2(z) * 180.0 / std::f64::consts::PI) as f32;
    self.pitch = (y.atan2(flat as f64) * 180.0 / std::f64::consts::PI) as f32;
    self.prev_yaw = self.yaw;
    self.prev_pitch = self.pitch;
}

    pub fn submerged_fraction(&self, world_map: &World) -> f64 {
        let bounds = self.base.bounding_box();
        let span = bounds.max_y - bounds.min_y;
        let mut submerged: f64 = 0.0;

        for slice in 0..BUOYANCY_SLICES {
            let from: f64 = slice as f64;
            let to: f64 = (slice + 1) as f64;
            let slices: f64 = BUOYANCY_SLICES as f64;
            let low = bounds.min_y + span * from / slices;
            let high = bounds.min_y + span * to / slices;
            let layer = rosebed_core::math::Aabb::new(
                bounds.min_x,
                low,
                bounds.min_z,
                bounds.max_x,
                high,
                bounds.max_z,
            );
            if physics::is_box_in_material(world_map, layer, Material::Water) {
                submerged += 1.0 / slices;
            }
        }

        submerged
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub bit: bool,
}

impl FishHook {
    pub fn tick(&mut self, world_map: &World, rand: &mut JavaRandom) -> Step {
    self.base.begin_tick();
    self.prev_yaw = self.yaw;
    self.prev_pitch = self.pitch;

    let mut step = Step::default();
    if self.shake > 0 {
        self.shake -= 1;
    }

    if self.in_ground {
        if world_map.get_block(BlockPos::new(self.tile[0], self.tile[1], self.tile[2]))
            == self.in_tile
        {
            self.ticks_in_ground += 1;
            if self.ticks_in_ground == STUCK_LIFETIME {
                self.dead = true;
            }
            return step;
        }

        self.in_ground = false;
        self.base.motion.x *= rand.next_float() as f64 * 0.2;
        self.base.motion.y *= rand.next_float() as f64 * 0.2;
        self.base.motion.z *= rand.next_float() as f64 * 0.2;
        self.ticks_in_ground = 0;
        self.ticks_in_air = 0;
    } else {
        self.ticks_in_air += 1;
    }

    let moved = self.base.r#move(world_map);
    if moved.blocked_y && self.base.motion.y <= 0.0 {
        self.settle_into(world_map);
    }
    if self.in_ground {
        return step;
    }

    let flat = util::sqrt_f(
        self.base.motion.x * self.base.motion.x + self.base.motion.z * self.base.motion.z,
    );
    self.yaw = (self.base.motion.x.atan2(self.base.motion.z) * 180.0 / std::f64::consts::PI) as f32;
    self.pitch = (self.base.motion.y.atan2(flat as f64) * 180.0 / std::f64::consts::PI) as f32;
    self.pitch = self.prev_pitch + (self.pitch - self.prev_pitch) * TURN_SMOOTHING;
    self.yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * TURN_SMOOTHING;

    let mut slip: f64 = DRAG;
    if self.base.on_ground || self.base.blocked_horizontally {
        slip = GROUND_DRAG;
    }

    let submerged = self.submerged_fraction(world_map);
    if submerged > 0.0 {
        if self.ticks_catchable > 0 {
            self.ticks_catchable -= 1;
        } else if rand.next_int_bound(BITE_CHANCE) == 0 {
            self.ticks_catchable = rand.next_int_bound(30) + 10;
            self.base.motion.y -= BITE_DIP;
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::splash,
                BITE_SPLASH_VOLUME,
                1.0 + (rand.next_float() - rand.next_float()) * 0.4,
            );
            step.bit = true;
        }
    }

    if self.ticks_catchable > 0 {
        let tug = rand.next_float() as f64
            * rand.next_float() as f64
            * rand.next_float() as f64;
        self.base.motion.y -= tug * BITE_DIP;
    }

    self.base.motion.y += BUOYANCY * (submerged * 2.0 - 1.0);
    if submerged > 0.0 {
        slip *= WATER_DRAG;
        self.base.motion.y *= WATER_SINK;
    }

    self.base.motion.x *= slip;
    self.base.motion.y *= slip;
    self.base.motion.z *= slip;
    step
}

    fn settle_into(&mut self, world_map: &World) {
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(self.base.position.y);
        let z = util::floor_double(self.base.position.z);
        let under = world_map.get_block(BlockPos::new(x, y - 1, z));
        if under == Block::air || under.is_liquid() {
            return;
        }

        self.tile = [x, y - 1, z];
        self.in_tile = under;
        self.in_ground = true;
        self.base.motion = Vec3::ZERO;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Catch {
    Nothing = 0,
    Fish = 1,
    Stuck = 2,
}

impl FishHook {
    pub fn reel_in(&mut self) -> Catch {
        self.dead = true;
        if self.ticks_catchable > 0 {
            return Catch::Fish;
        }
        if self.in_ground {
            return Catch::Stuck;
        }
        Catch::Nothing
    }

    pub fn pull_toward(&self, angler: Vec3) -> Vec3 {
        let dx = angler.x - self.base.position.x;
        let dy = angler.y - self.base.position.y;
        let dz = angler.z - self.base.position.z;
        let distance = util::sqrt_f(dx * dx + dy * dy + dz * dz);
        Vec3::new(
            dx * REEL_PULL,
            dy * REEL_PULL + util::sqrt_f(distance as f64) as f64 * REEL_LIFT,
            dz * REEL_PULL,
        )
    }

    pub fn out_of_range(&self, angler: Vec3) -> bool {
        let dx = angler.x - self.base.position.x;
        let dy = angler.y - self.base.position.y;
        let dz = angler.z - self.base.position.z;
        dx * dx + dy * dy + dz * dz > REEL_RANGE_SQUARED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_chunk::chunk;

    use crate::test_support::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_cast_bobber_leaves_the_rod_with_the_speed_entity_fish_gives_it() {
        let mut rand = JavaRandom::new(7);
        let mut player = Player::spawn(Vec3::new(8.5, 12.0, 8.5));
        player.yaw = 0.0;
        player.pitch = 0.0;

        let hook = cast_by(&player, &mut rand);
        assert_eq!(SIZE, hook.base.width);
        assert!(hook.base.motion.z > 0.5);
        assert!(hook.base.motion.x.abs() < 0.1);
        assert_eq!(player.base.id, hook.angler);
    }

    #[test]
    fn a_bobber_floats_where_it_lands_in_water() {
        let mut w = flat_world(4);
        for x in 0..chunk::WIDTH {
            for z in 0..chunk::WIDTH {
                w.get_chunk_mut(0, 0)
                    .unwrap()
                    .set_block(x as u32, 4, z as u32, Block::stationary_water);
            }
        }

        let mut rand = JavaRandom::new(1);
        let mut hook = FishHook {
            base: Entity::init(Vec3::new(8.5, 8.0, 8.5), SIZE, SIZE),
            ..FishHook::default()
        };

        for _ in 0..200 {
            let _ = hook.tick(&w, &mut rand);
        }

        assert!(hook.base.position.y > 4.0);
        assert!(hook.base.position.y < 6.0);
        assert!(!hook.in_ground);
    }

    #[test]
    fn a_bobber_that_hits_the_ground_sticks_and_eventually_gives_up() {
        let w = flat_world(12);

        let mut rand = JavaRandom::new(1);
        let mut hook = FishHook {
            base: Entity::init(Vec3::new(8.5, 14.0, 8.5), SIZE, SIZE),
            ..FishHook::default()
        };

        for _ in 0..40 {
            let _ = hook.tick(&w, &mut rand);
        }
        assert!(hook.in_ground);
        assert_eq!(Block::stone, hook.in_tile);

        hook.ticks_in_ground = STUCK_LIFETIME - 1;
        let _ = hook.tick(&w, &mut rand);
        assert!(hook.dead);
    }

    #[test]
    fn reeling_in_reports_what_was_on_the_line() {
        let mut empty = FishHook {
            base: Entity::init(Vec3::ZERO, SIZE, SIZE),
            ..FishHook::default()
        };
        assert_eq!(Catch::Nothing, empty.reel_in());
        assert!(empty.dead);

        let mut biting = FishHook {
            base: Entity::init(Vec3::ZERO, SIZE, SIZE),
            ..FishHook::default()
        };
        biting.ticks_catchable = 5;
        assert_eq!(Catch::Fish, biting.reel_in());

        let mut snagged = FishHook {
            base: Entity::init(Vec3::ZERO, SIZE, SIZE),
            ..FishHook::default()
        };
        snagged.in_ground = true;
        assert_eq!(Catch::Stuck, snagged.reel_in());
    }

    #[test]
    fn the_line_runs_from_the_bobber_to_the_rod_tip_and_sags_between() {
        let mut hook = FishHook {
            base: Entity::init(Vec3::new(8.5, 12.0, 16.5), SIZE, SIZE),
            ..FishHook::default()
        };
        hook.base.prev_position = hook.base.position;

        let angler = Angler {
            eye: Vec3::new(8.5, 13.0, 8.5),
            yaw: 0.0,
            pitch: 0.0,
            body_yaw: 0.0,
            swing: 0.0,
            third_person: false,
        };
        let tip = rod_tip(angler);

        let start = hook.line_point(tip, 0, 1.0);
        approx(hook.base.position.x, start.x, 1.0e-9);
        approx(hook.base.position.y + LINE_LIFT, start.y, 1.0e-9);
        approx(hook.base.position.z, start.z, 1.0e-9);

        let end = hook.line_point(tip, LINE_SEGMENTS, 1.0);
        approx(tip.x, end.x, 1.0e-9);
        approx(tip.y, end.y, 1.0e-9);
        approx(tip.z, end.z, 1.0e-9);

        let middle = hook.line_point(tip, LINE_SEGMENTS / 2, 1.0);
        let straight = (start.y + end.y) / 2.0;
        assert!(middle.y < straight);
    }

    #[test]
    fn the_rod_tip_sits_off_the_anglers_hand_and_swings_with_the_cast() {
        let facing = Angler {
            eye: Vec3::new(8.5, 13.0, 8.5),
            yaw: 0.0,
            pitch: 0.0,
            body_yaw: 0.0,
            swing: 0.0,
            third_person: false,
        };

        let still = rod_tip(facing);
        approx(8.0, still.x, 1.0e-6);
        approx(9.3, still.z, 1.0e-6);

        let mut mid_swing = facing;
        mid_swing.swing = 0.25;
        let swung = rod_tip(mid_swing);
        assert!((swung.x - still.x).abs() > 1.0e-3 || (swung.y - still.y).abs() > 1.0e-3);

        let mut behind = facing;
        behind.third_person = true;
        let over_shoulder = rod_tip(behind);
        approx(13.0 - 0.45, over_shoulder.y, 1.0e-9);
    }
}
