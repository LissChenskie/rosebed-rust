//! Port of `src/game/entity/Thrown.zig`.

use std::f32::consts::PI;

use rosebed_core::math::Vec3;
use rosebed_core::math::util::{cos, sin};
use rosebed_core::world::JavaRandom;

use crate::projectile::{self, BubbleTrail, ProjectileBody};
use crate::shim::entity::{Entity, Id, NO_ID};
use crate::shim::item::Item;
use crate::shim::player::Player;
use crate::shim::raycast::{self, Hit};
use crate::shim::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Egg,
    Snowball,
}

impl Kind {
    pub fn item(self) -> Item {
        match self {
            Kind::Egg => Item::Egg,
            Kind::Snowball => Item::Snowball,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Thrown {
    pub kind: Kind,
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub owner: Id,
    pub from_player: bool,
    pub ticks_in_air: i32,
    pub dead: bool,
}

pub const SIZE: f64 = 0.25;
pub const HIT_BORDER: f64 = 0.3;
pub const OWNER_GRACE_TICKS: i32 = 5;
pub const BUBBLES_PER_TRAIL: usize = 4;
pub const POOF_PARTICLES: usize = 8;
pub const HATCH_CHANCE: i32 = 8;
pub const BROOD_CHANCE: i32 = 32;
pub const BROOD_SIZE: usize = 4;

const EYE_OFFSET: f32 = 0.12;
const HAND_OFFSET: f32 = 0.16;
const HAND_DROP: f32 = 0.1;
const LAUNCH_SPEED: f32 = 1.5;
const LAUNCH_SPREAD: f32 = 1.0;

impl Thrown {
    /// Rust stand-in for Zig's struct-literal defaults: `kind` and `base` are
    /// the only fields without one.
    pub fn new(kind: Kind, base: Entity) -> Thrown {
        Thrown {
            kind,
            base,
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            owner: NO_ID,
            from_player: false,
            ticks_in_air: 0,
            dead: false,
        }
    }
}

impl ProjectileBody for Thrown {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }

    fn yaw(&self) -> f32 {
        self.yaw
    }

    fn set_yaw(&mut self, value: f32) {
        self.yaw = value;
    }

    fn pitch(&self) -> f32 {
        self.pitch
    }

    fn set_pitch(&mut self, value: f32) {
        self.pitch = value;
    }

    fn prev_yaw(&self) -> f32 {
        self.prev_yaw
    }

    fn set_prev_yaw(&mut self, value: f32) {
        self.prev_yaw = value;
    }

    fn prev_pitch(&self) -> f32 {
        self.prev_pitch
    }

    fn set_prev_pitch(&mut self, value: f32) {
        self.prev_pitch = value;
    }
}

pub fn thrown_by(kind: Kind, player: &Player, rand: &mut JavaRandom) -> Thrown {
    let eye = player.eye_position();
    let yaw_radians = player.yaw / 180.0 * PI;
    let pitch_radians = player.pitch / 180.0 * PI;

    let position = Vec3::new(
        eye.x - (cos(yaw_radians) * HAND_OFFSET) as f64,
        eye.y + EYE_OFFSET as f64 - HAND_DROP as f64,
        eye.z - (sin(yaw_radians) * HAND_OFFSET) as f64,
    );

    let mut thrown = Thrown::new(kind, Entity::init(position, SIZE, SIZE));
    thrown.owner = player.base.id;
    thrown.from_player = true;

    let heading = Vec3::new(
        (-(sin(yaw_radians) * cos(pitch_radians))) as f64,
        (-sin(pitch_radians)) as f64,
        (cos(yaw_radians) * cos(pitch_radians)) as f64,
    );
    thrown.set_heading(heading, LAUNCH_SPEED, LAUNCH_SPREAD, rand);
    thrown
}

pub fn dispensed_from(
    kind: Kind,
    from: Vec3,
    toward: Vec3,
    speed: f32,
    spread: f32,
    rand: &mut JavaRandom,
) -> Thrown {
    let mut thrown = Thrown::new(kind, Entity::init(from, SIZE, SIZE));
    thrown.set_heading(toward, speed, spread, rand);
    thrown
}

impl Thrown {
    fn set_heading(&mut self, direction: Vec3, speed: f32, spread: f32, rand: &mut JavaRandom) {
        projectile::set_heading(self, direction, speed, spread, rand);
    }

    pub fn settle(&mut self, world_map: &World) {
        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.base.update_water_state(world_map);
        if self.base.position.y < projectile::VOID_FLOOR {
            self.dead = true;
        }
        self.ticks_in_air += 1;
    }

    pub fn block_impact(&self, world_map: &World) -> Option<Hit> {
        raycast::cast_collision(world_map, self.base.position, self.base.motion, 1.0)
    }
}

pub fn hatched(rand: &mut JavaRandom) -> usize {
    if rand.next_int_bound(HATCH_CHANCE) != 0 {
        return 0;
    }
    if rand.next_int_bound(BROOD_CHANCE) == 0 {
        BROOD_SIZE
    } else {
        1
    }
}

impl Thrown {
    pub fn fly(&mut self) -> Option<BubbleTrail> {
        projectile::fly(self)
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
    }

    pub fn render_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::block::Block;
    use crate::shim::player::EYE_HEIGHT;
    use crate::shim::world::World;
    use crate::shim::world::testing::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn an_egg_leaves_the_hand_at_eye_height_at_one_and_a_half_blocks_a_tick() {
        let mut rand = JavaRandom::new(4);
        let mut player = Player::spawn(Vec3::new(8.0, 10.0, 8.0));
        player.yaw = 0.0;
        player.pitch = 0.0;

        let egg = thrown_by(Kind::Egg, &player, &mut rand);

        approx(8.0 - 0.16, egg.base.position.x, 1.0e-6);
        approx(10.0 + EYE_HEIGHT + 0.12 - 0.1, egg.base.position.y, 1.0e-6);
        approx(8.0, egg.base.position.z, 1.0e-6);

        let speed = (egg.base.motion.x * egg.base.motion.x
            + egg.base.motion.y * egg.base.motion.y
            + egg.base.motion.z * egg.base.motion.z)
            .sqrt();
        approx(1.5, speed, 0.02);
        assert!(egg.base.motion.z > 1.4);
        assert!(egg.from_player);
        assert_eq!(player.base.id, egg.owner);
    }

    #[test]
    fn an_egg_in_open_air_arcs_downward_and_keeps_most_of_its_speed() {
        let mut w = World::init();
        let _ = w.create_chunk(0, 0);

        let mut rand = JavaRandom::new(3);
        let player = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        let mut egg = thrown_by(Kind::Egg, &player, &mut rand);

        let started = egg.base.position.z;
        egg.settle(&w);
        assert!(egg.block_impact(&w).is_none());
        assert!(egg.fly().is_none());

        assert!(egg.base.position.z - started > 1.4);
        assert!(egg.base.motion.y < 0.0);
        assert_eq!(1, egg.ticks_in_air);
    }

    #[test]
    fn an_egg_that_meets_a_wall_reports_where_it_would_strike_it() {
        let mut w = flat_world(1);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(10, 5, 8, Block::Stone);

        let mut egg = Thrown::new(
            Kind::Egg,
            Entity::init(Vec3::new(8.5, 5.5, 8.5), SIZE, SIZE),
        );
        egg.base.motion = Vec3::new(1.5, 0.0, 0.0);
        egg.settle(&w);

        let hit = egg.block_impact(&w).unwrap();
        assert_eq!(10, hit.pos.x);
    }

    #[test]
    fn an_egg_trails_bubbles_once_it_is_under_water() {
        let mut w = flat_world(1);
        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for y in 1..6u32 {
                for x in 6..12u32 {
                    chunk.set_block(x, y, 8, Block::StationaryWater);
                }
            }
        }

        let mut egg = Thrown::new(
            Kind::Egg,
            Entity::init(Vec3::new(8.5, 3.5, 8.5), SIZE, SIZE),
        );
        egg.base.motion = Vec3::new(0.5, 0.0, 0.0);
        egg.settle(&w);
        assert!(egg.base.in_water);

        let trail = egg.fly().unwrap();
        assert!(trail.position.x < egg.base.position.x);
        approx(
            (0.5f32 * projectile::WATER_DRAG) as f64,
            egg.base.motion.x,
            1.0e-9,
        );
    }

    #[test]
    fn an_egg_hatches_about_one_throw_in_eight_and_a_whole_brood_far_more_rarely() {
        let mut rand = JavaRandom::new(9);

        let mut hatches: usize = 0;
        let mut broods: usize = 0;
        for _ in 0..4096 {
            let chicks = hatched(&mut rand);
            if chicks == 0 {
                continue;
            }
            hatches += 1;
            if chicks == BROOD_SIZE {
                broods += 1;
            }
        }

        assert!(hatches > 4096 / 12 && hatches < 4096 / 5);
        assert!(broods > 0 && broods < hatches / 4);
    }
}
