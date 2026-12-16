//! Port of `src/game/entity/Arrow.zig`.

use std::f32::consts::PI;

use rosebed_core::math::Vec3;
use rosebed_core::math::util::{cos, sin, sqrt_f};
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::projectile::{self, BubbleTrail, ProjectileBody};
use crate::shim::block::Block;
use crate::shim::entity::{Entity, Id, NO_ID};
use crate::shim::entity_nbt;
use crate::shim::player::Player;
use crate::shim::raycast::{self, Hit};
use crate::shim::world::World;

#[derive(Clone, Debug)]
pub struct Arrow {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub tile: [i32; 3],
    pub in_tile: Block,
    pub in_tile_metadata: u8,
    pub in_ground: bool,
    pub from_player: bool,
    pub owner: Id,
    pub shake: i32,
    pub ticks_in_ground: i32,
    pub ticks_in_air: i32,
    pub dead: bool,
}

pub const SIZE: f64 = 0.5;
pub const DAMAGE: i32 = 4;
pub const HIT_BORDER: f64 = 0.3;
pub const OWNER_GRACE_TICKS: i32 = 5;
pub const BUBBLES_PER_TRAIL: usize = 4;
pub const SHAKE_TICKS: i32 = 7;
pub const IMPACT_VOLUME: f32 = 1.0;

const EYE_OFFSET: f32 = 0.12;
const HAND_OFFSET: f32 = 0.16;
const HAND_DROP: f32 = 0.1;
const LAUNCH_SPEED: f32 = 1.5;
const LAUNCH_SPREAD: f32 = 1.0;
const GROUND_LIFETIME: i32 = 1200;
const STICK_BACKOFF: f32 = 0.05;
const DEFLECT_REBOUND: f32 = -0.1;
const POP_OUT_SCALE: f32 = 0.2;

impl Arrow {
    /// Rust stand-in for Zig's struct-literal defaults: `base` is the only
    /// field without one.
    pub fn new(base: Entity) -> Arrow {
        Arrow {
            base,
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            tile: [-1, -1, -1],
            in_tile: Block::Air,
            in_tile_metadata: 0,
            in_ground: false,
            from_player: false,
            owner: NO_ID,
            shake: 0,
            ticks_in_ground: 0,
            ticks_in_air: 0,
            dead: false,
        }
    }
}

impl ProjectileBody for Arrow {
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

pub fn impact_pitch(rand: &mut JavaRandom) -> f32 {
    1.2 / (rand.next_float() * 0.2 + 0.9)
}

pub fn shot_by(player: &Player, rand: &mut JavaRandom) -> Arrow {
    let eye = player.eye_position();
    let yaw_radians = player.yaw / 180.0 * PI;
    let pitch_radians = player.pitch / 180.0 * PI;

    let position = Vec3::new(
        eye.x - (cos(yaw_radians) * HAND_OFFSET) as f64,
        eye.y + EYE_OFFSET as f64 - HAND_DROP as f64,
        eye.z - (sin(yaw_radians) * HAND_OFFSET) as f64,
    );

    let mut arrow = Arrow::new(Entity::init(position, SIZE, SIZE));
    arrow.from_player = true;
    arrow.owner = player.base.id;

    let heading = Vec3::new(
        (-(sin(yaw_radians) * cos(pitch_radians))) as f64,
        (-sin(pitch_radians)) as f64,
        (cos(yaw_radians) * cos(pitch_radians)) as f64,
    );
    arrow.set_heading(heading, LAUNCH_SPEED, LAUNCH_SPREAD, rand);
    arrow
}

pub fn loosed_by(
    owner: Id,
    from: Vec3,
    toward: Vec3,
    speed: f32,
    spread: f32,
    rand: &mut JavaRandom,
) -> Arrow {
    let mut arrow = Arrow {
        owner,
        ..Arrow::new(Entity::init(from, SIZE, SIZE))
    };
    arrow.set_heading(toward, speed, spread, rand);
    arrow
}

impl Arrow {
    fn set_heading(&mut self, direction: Vec3, speed: f32, spread: f32, rand: &mut JavaRandom) {
        projectile::set_heading(self, direction, speed, spread, rand);
        self.ticks_in_ground = 0;
    }

    pub fn settle(&mut self, world_map: &World, rand: &mut JavaRandom) -> bool {
        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.base.update_water_state(world_map);
        if self.base.position.y < projectile::VOID_FLOOR {
            self.dead = true;
        }

        if self.buried_in_tile(world_map) {
            self.in_ground = true;
        }
        if self.shake > 0 {
            self.shake -= 1;
        }

        if !self.in_ground {
            self.ticks_in_air += 1;
            return false;
        }

        let pos = BlockPos::new(self.tile[0], self.tile[1], self.tile[2]);
        let block = world_map.get_block(pos);
        let metadata = world_map.get_block_metadata(pos);
        if block == self.in_tile && metadata == self.in_tile_metadata {
            self.ticks_in_ground += 1;
            if self.ticks_in_ground == GROUND_LIFETIME {
                self.dead = true;
            }
            return true;
        }

        self.in_ground = false;
        self.base.motion.x *= rand.next_float() as f64 * POP_OUT_SCALE as f64;
        self.base.motion.y *= rand.next_float() as f64 * POP_OUT_SCALE as f64;
        self.base.motion.z *= rand.next_float() as f64 * POP_OUT_SCALE as f64;
        self.ticks_in_ground = 0;
        self.ticks_in_air = 0;
        true
    }

    fn buried_in_tile(&self, world_map: &World) -> bool {
        let pos = BlockPos::new(self.tile[0], self.tile[1], self.tile[2]);
        let block = world_map.get_block(pos);
        if !block.is_solid() {
            return false;
        }

        let bounds = block.selection_bounds(world_map.get_block_metadata(pos));
        let point = [
            self.base.position.x,
            self.base.position.y,
            self.base.position.z,
        ];
        for axis in 0..3 {
            let base = self.tile[axis] as f64;
            if point[axis] <= base + bounds.min[axis] as f64
                || point[axis] >= base + bounds.max[axis] as f64
            {
                return false;
            }
        }
        true
    }

    pub fn block_impact(&self, world_map: &World) -> Option<Hit> {
        raycast::cast_collision(world_map, self.base.position, self.base.motion, 1.0)
    }

    pub fn reached_this_tick(&self, fraction: f64) -> Vec3 {
        Vec3::new(
            self.base.position.x + self.base.motion.x * fraction,
            self.base.position.y + self.base.motion.y * fraction,
            self.base.position.z + self.base.motion.z * fraction,
        )
    }

    pub fn stick_into(&mut self, world_map: &World, hit: Hit) {
        self.tile = [hit.pos.x, hit.pos.y, hit.pos.z];
        self.in_tile = world_map.get_block(hit.pos);
        self.in_tile_metadata = world_map.get_block_metadata(hit.pos);

        let reach = self.reached_this_tick(hit.distance);
        let dx: f64 = (reach.x - self.base.position.x) as f32 as f64;
        let dy: f64 = (reach.y - self.base.position.y) as f32 as f64;
        let dz: f64 = (reach.z - self.base.position.z) as f32 as f64;
        self.base.motion = Vec3::new(dx, dy, dz);

        let length: f64 = sqrt_f(dx * dx + dy * dy + dz * dz) as f64;
        self.base.position.x -= dx / length * STICK_BACKOFF as f64;
        self.base.position.y -= dy / length * STICK_BACKOFF as f64;
        self.base.position.z -= dz / length * STICK_BACKOFF as f64;

        self.in_ground = true;
        self.shake = SHAKE_TICKS;
    }

    pub fn deflect(&mut self) {
        self.base.motion.x *= DEFLECT_REBOUND as f64;
        self.base.motion.y *= DEFLECT_REBOUND as f64;
        self.base.motion.z *= DEFLECT_REBOUND as f64;
        self.yaw += 180.0;
        self.prev_yaw += 180.0;
        self.ticks_in_air = 0;
    }

    pub fn fly(&mut self) -> Option<BubbleTrail> {
        projectile::fly(self)
    }

    pub fn can_be_picked_up(&self) -> bool {
        self.in_ground && self.from_player && self.shake <= 0
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
    }

    pub fn render_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }

    pub fn to_record(&self) -> entity_nbt::Arrow {
        entity_nbt::Arrow {
            base: entity_nbt::Base {
                position: Vec3::new(
                    self.base.position.x,
                    self.base.position.y + self.base.y_size,
                    self.base.position.z,
                ),
                motion: self.base.motion,
                yaw: self.yaw,
                pitch: self.pitch,
                fall_distance: 0.0,
                fire: 0,
                air: 300,
                on_ground: self.base.on_ground,
            },
            tile: [
                self.tile[0] as i16,
                self.tile[1] as i16,
                self.tile[2] as i16,
            ],
            in_tile: self.in_tile as u8,
            in_data: self.in_tile_metadata,
            shake: self.shake.max(0) as u8,
            in_ground: self.in_ground,
            from_player: self.from_player,
        }
    }
}

pub fn from_record(record: entity_nbt::Arrow) -> Arrow {
    let mut arrow = Arrow::new(Entity::init(record.base.position, SIZE, SIZE));
    arrow.yaw = record.base.yaw;
    arrow.pitch = record.base.pitch;
    arrow.prev_yaw = record.base.yaw;
    arrow.prev_pitch = record.base.pitch;
    arrow.tile = [
        record.tile[0] as i32,
        record.tile[1] as i32,
        record.tile[2] as i32,
    ];
    arrow.in_tile = Block::from_backing_int(record.in_tile);
    arrow.in_tile_metadata = record.in_data & 0x0F;
    arrow.in_ground = record.in_ground;
    arrow.from_player = record.from_player;
    arrow.shake = record.shake as i32;
    arrow.base.motion = record.base.motion;
    arrow.base.on_ground = record.base.on_ground;
    arrow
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

    fn test_player(position: Vec3, yaw: f32, pitch: f32) -> Player {
        let mut player = Player::spawn(position);
        player.yaw = yaw;
        player.pitch = pitch;
        player
    }

    #[test]
    fn an_arrow_leaves_the_bow_at_eye_height_just_off_the_hand_at_one_and_a_half_blocks_a_tick() {
        let mut rand = JavaRandom::new(4);
        let player = test_player(Vec3::new(8.0, 10.0, 8.0), 0.0, 0.0);
        let arrow = shot_by(&player, &mut rand);

        approx(8.0 - 0.16, arrow.base.position.x, 1.0e-6);
        approx(
            10.0 + EYE_HEIGHT + 0.12 - 0.1,
            arrow.base.position.y,
            1.0e-6,
        );
        approx(8.0, arrow.base.position.z, 1.0e-6);

        let speed = (arrow.base.motion.x * arrow.base.motion.x
            + arrow.base.motion.y * arrow.base.motion.y
            + arrow.base.motion.z * arrow.base.motion.z)
            .sqrt();
        approx(1.5, speed, 0.02);
        assert!(arrow.base.motion.z > 1.4);
        assert!(arrow.from_player);
    }

    #[test]
    fn the_shot_scatters_around_where_the_bow_was_pointed() {
        let mut rand = JavaRandom::new(7);
        let player = test_player(Vec3::new(8.0, 10.0, 8.0), 0.0, 0.0);

        let mut spread_seen = false;
        for _ in 0..50 {
            let arrow = shot_by(&player, &mut rand);
            assert!(arrow.base.motion.x.abs() < 0.05);
            assert!(arrow.base.motion.y.abs() < 0.05);
            if arrow.base.motion.x != 0.0 {
                spread_seen = true;
            }
        }
        assert!(spread_seen);
    }

    #[test]
    fn an_arrow_in_open_air_arcs_downward_and_keeps_most_of_its_speed() {
        let mut w = World::init();
        let _ = w.create_chunk(0, 0);

        let mut rand = JavaRandom::new(3);
        let player = test_player(Vec3::new(8.0, 40.0, 8.0), 0.0, 0.0);
        let mut arrow = shot_by(&player, &mut rand);

        let started = arrow.base.position.z;
        assert!(!arrow.settle(&w, &mut rand));
        assert!(arrow.block_impact(&w).is_none());
        assert!(arrow.fly().is_none());

        assert!(arrow.base.position.z - started > 1.4);
        assert!(arrow.base.motion.y < 0.0);
        assert!(arrow.base.motion.z > (1.4f32 * projectile::DRAG - 0.01f32) as f64);
        assert_eq!(1, arrow.ticks_in_air);
    }

    #[test]
    fn an_arrow_that_meets_a_wall_stops_just_short_of_it_and_sticks() {
        let mut w = flat_world(1);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(10, 5, 8, Block::Stone);

        let mut rand = JavaRandom::new(3);
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.5, 5.5, 8.5), SIZE, SIZE));
        arrow.base.motion = Vec3::new(1.5, 0.0, 0.0);

        assert!(!arrow.settle(&w, &mut rand));
        let hit = arrow.block_impact(&w).unwrap();
        assert_eq!(10, hit.pos.x);

        arrow.stick_into(&w, hit);
        let _ = arrow.fly();

        assert!(arrow.in_ground);
        assert_eq!(SHAKE_TICKS, arrow.shake);
        assert_eq!(Block::Stone, arrow.in_tile);
        approx(10.0 - 0.05, arrow.base.position.x, 1.0e-6);
    }

    #[test]
    fn an_arrow_flies_straight_through_grass_without_sticking_in_it() {
        let mut w = flat_world(1);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(9, 5, 8, Block::TallGrass);

        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.5, 5.5, 8.5), SIZE, SIZE));
        arrow.base.motion = Vec3::new(1.0, 0.0, 0.0);

        assert!(arrow.block_impact(&w).is_none());
    }

    #[test]
    fn an_arrow_stuck_in_a_block_that_is_mined_away_drops_out_of_it() {
        let mut w = flat_world(1);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(10, 5, 8, Block::Stone);

        let mut rand = JavaRandom::new(3);
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.5, 5.5, 8.5), SIZE, SIZE));
        arrow.base.motion = Vec3::new(1.5, 0.0, 0.0);
        let _ = arrow.settle(&w, &mut rand);
        arrow.stick_into(&w, arrow.block_impact(&w).unwrap());
        let _ = arrow.fly();

        assert!(arrow.settle(&w, &mut rand));
        assert!(arrow.in_ground);
        assert_eq!(1, arrow.ticks_in_ground);

        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(10, 5, 8, Block::Air);
        assert!(arrow.settle(&w, &mut rand));
        assert!(!arrow.in_ground);
        assert_eq!(0, arrow.ticks_in_ground);
        assert!(arrow.base.motion.x.abs() < (1.5f32 * POP_OUT_SCALE) as f64);
    }

    #[test]
    fn an_arrow_left_in_the_ground_gives_up_after_a_minute() {
        let w = flat_world(1);

        let mut rand = JavaRandom::new(3);
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.5, 0.5, 8.5), SIZE, SIZE));
        arrow.tile = [8, 0, 8];
        arrow.in_tile = w.get_block(BlockPos::new(8, 0, 8));
        arrow.in_ground = true;

        for _ in 0..GROUND_LIFETIME - 1 {
            assert!(arrow.settle(&w, &mut rand));
            assert!(!arrow.dead);
        }
        assert!(arrow.settle(&w, &mut rand));
        assert!(arrow.dead);
    }

    #[test]
    fn an_arrow_cannot_be_picked_up_until_it_has_stopped_shaking() {
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.0, 5.0, 8.0), SIZE, SIZE));
        arrow.from_player = true;
        assert!(!arrow.can_be_picked_up());

        arrow.in_ground = true;
        arrow.shake = SHAKE_TICKS;
        assert!(!arrow.can_be_picked_up());

        arrow.shake = 0;
        assert!(arrow.can_be_picked_up());

        arrow.from_player = false;
        assert!(!arrow.can_be_picked_up());
    }

    #[test]
    fn an_arrow_shot_into_water_slows_down_and_trails_bubbles() {
        let mut w = flat_world(1);
        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for y in 1..6u32 {
                for x in 6..12u32 {
                    chunk.set_block(x, y, 8, Block::StationaryWater);
                }
            }
        }

        let mut rand = JavaRandom::new(3);
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.5, 3.5, 8.5), SIZE, SIZE));
        arrow.base.motion = Vec3::new(0.5, 0.0, 0.0);

        assert!(!arrow.settle(&w, &mut rand));
        assert!(arrow.base.in_water);
        let trail = arrow.fly().unwrap();

        assert!(trail.position.x < arrow.base.position.x);
        approx(
            (0.5f32 * projectile::WATER_DRAG) as f64,
            arrow.base.motion.x,
            1.0e-9,
        );
    }

    #[test]
    fn a_deflected_arrow_turns_around_and_loses_almost_all_its_speed() {
        let mut arrow = Arrow::new(Entity::init(Vec3::new(8.0, 5.0, 8.0), SIZE, SIZE));
        arrow.base.motion = Vec3::new(1.0, 0.5, -1.0);
        arrow.yaw = 90.0;
        arrow.prev_yaw = 90.0;
        arrow.ticks_in_air = 12;

        arrow.deflect();

        approx(-0.1, arrow.base.motion.x, 1.0e-7);
        approx(0.1, arrow.base.motion.z, 1.0e-7);
        assert_eq!(270.0f32, arrow.yaw);
        assert_eq!(0, arrow.ticks_in_air);
    }
}
