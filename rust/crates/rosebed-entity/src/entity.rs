//! Port of `src/game/Entity.zig`.
//!
//! Ownership adaptations from Zig:
//! - `Entity` stays a plain value struct. Zig's `self: Entity` and `*Entity`
//!   receivers become `&self`/`&mut self`; read-only by-value parameters
//!   (`dismountPosition(mount: Entity)`) become references.
//! - The `anytype` helpers (`stepRemote`, `updateRenderYaw`, `playFallSound`)
//!   reflect over a body's fields with `@hasField`. Rust has no field
//!   reflection, so bodies implement traits instead: [`HasBase`] for the
//!   embedded `base: Entity`, and [`RemoteBody`]/[`RenderYawBody`] for the
//!   optional view angles. A body without yaw/pitch simply reports `None`,
//!   which is exactly what `@hasField` returning false meant.
//! - Allocator lifetimes (`world.testing.flatWorld` + `w.deinit()`) become
//!   ordinary ownership: [`World`] owns its chunks and drops them, so the
//!   ported tests have no `deinit` call.
//!
//! `src/world/block.zig`, `src/world/fluid.zig`, `src/world/World.zig` and
//! `src/game/physics.zig` come from the real `rosebed-block`, `rosebed-fluid`,
//! `rosebed-world` and `rosebed-game-physics` ports. The entity crate used to
//! keep a local adapter for the physics port; it is gone now that
//! `rosebed-game-physics` takes the real `World` and `Block` types.

use std::f64::consts::PI;

use rosebed_block::block::{self, Block};
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_game_physics::physics;
use rosebed_world::world::World;

pub type Id = u32;
pub const NO_ID: Id = 0;

#[derive(Clone, Debug)]
pub struct Entity {
    pub id: Id,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub blocked_horizontally: bool,
    pub in_water: bool,
    pub in_web: bool,
    pub sneaking: bool,
    pub triggers_walking: bool,
    pub distance_walked: f32,
    pub prev_distance_walked: f32,
    pub next_step_distance: i32,
    pub stepped_on: Option<[i32; 3]>,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
    pub y_size: f64,
    pub remote: Option<Remote>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Remote {
    pub server_x: i32,
    pub server_y: i32,
    pub server_z: i32,
    pub position: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub increments: i32,
}

impl Default for Remote {
    fn default() -> Remote {
        Remote {
            server_x: 0,
            server_y: 0,
            server_z: 0,
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            increments: 0,
        }
    }
}

impl Remote {
    pub const SCALE: f64 = 32.0;
    pub const INCREMENTS_PER_UPDATE: i32 = 3;
    pub const BOAT_EXTRA_INCREMENTS: i32 = 4;
    pub const MINECART_EXTRA_INCREMENTS: i32 = 2;
    pub const TELEPORT_LIFT: f64 = 1.0 / 64.0;

    pub fn decode(value: i32) -> f64 {
        value as f64 / Self::SCALE
    }

    pub fn at(x: i32, y: i32, z: i32) -> Remote {
        Remote {
            server_x: x,
            server_y: y,
            server_z: z,
            position: Vec3::new(Self::decode(x), Self::decode(y), Self::decode(z)),
            ..Remote::default()
        }
    }

    pub fn teleport_to(&mut self, x: i32, y: i32, z: i32, yaw: f32, pitch: f32, lift: bool) {
        self.server_x = x;
        self.server_y = y;
        self.server_z = z;
        self.aim_at(
            Self::decode(x),
            Self::decode(y) + if lift { Self::TELEPORT_LIFT } else { 0.0 },
            Self::decode(z),
            yaw,
            pitch,
        );
    }

    pub fn shift_by(&mut self, dx: i8, dy: i8, dz: i8, yaw: f32, pitch: f32) {
        self.server_x += dx as i32;
        self.server_y += dy as i32;
        self.server_z += dz as i32;
        self.aim_at(
            Self::decode(self.server_x),
            Self::decode(self.server_y),
            Self::decode(self.server_z),
            yaw,
            pitch,
        );
    }

    fn aim_at(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        self.position = Vec3::new(x, y, z);
        self.yaw = yaw as f64;
        self.pitch = pitch as f64;
        self.increments = Self::INCREMENTS_PER_UPDATE;
    }
}

/// Rust stand-in for `body.base`: anything embedding an `Entity`.
pub trait HasBase {
    fn base(&self) -> &Entity;
    fn base_mut(&mut self) -> &mut Entity;
}

/// Rust stand-in for `@hasField(@TypeOf(body.*), "yaw")` in `stepRemote`.
/// Bodies without view angles keep the default `None`/no-op accessors.
pub trait RemoteBody: HasBase {
    fn yaw(&self) -> Option<f32> {
        None
    }

    fn set_yaw(&mut self, _value: f32) {}

    fn pitch(&self) -> Option<f32> {
        None
    }

    fn set_pitch(&mut self, _value: f32) {}
}

/// The view fields `updateRenderYaw` touches on `Player`/`Animal`.
pub trait RenderYawBody: HasBase {
    fn yaw(&self) -> f32;
    fn prev_yaw(&self) -> f32;
    fn set_prev_yaw(&mut self, value: f32);
    fn pitch(&self) -> f32;
    fn prev_pitch(&self) -> f32;
    fn set_prev_pitch(&mut self, value: f32);
    fn render_yaw(&self) -> f32;
    fn set_render_yaw(&mut self, value: f32);
    fn prev_render_yaw(&self) -> f32;
    fn set_prev_render_yaw(&mut self, value: f32);
}

pub fn step_remote<B: RemoteBody>(body: &mut B) {
    let Some(remote) = body.base().remote else {
        return;
    };
    if remote.increments <= 0 {
        return;
    }

    let steps = remote.increments as f64;
    let position = body.base().position;
    let x = position.x + (remote.position.x - position.x) / steps;
    let y = position.y + (remote.position.y - position.y) / steps;
    let z = position.z + (remote.position.z - position.z) / steps;

    if let (Some(yaw), Some(pitch)) = (body.yaw(), body.pitch()) {
        let mut turn = remote.yaw - yaw as f64;
        while turn < -180.0 {
            turn += 360.0;
        }
        while turn >= 180.0 {
            turn -= 360.0;
        }

        body.set_yaw((yaw as f64 + turn / steps) as f32);
        body.set_pitch((pitch as f64 + (remote.pitch - pitch as f64) / steps) as f32);
    }
    if let Some(remote) = body.base_mut().remote.as_mut() {
        remote.increments -= 1;
    }
    body.base_mut().position = Vec3::new(x, y, z);
}

pub fn wrap_degrees(value: f32) -> f32 {
    let mut wrapped = value;
    while wrapped < -180.0 {
        wrapped += 360.0;
    }
    while wrapped >= 180.0 {
        wrapped -= 360.0;
    }
    wrapped
}

pub fn update_render_yaw<B: RenderYawBody>(body: &mut B) {
    let position = body.base().position;
    let prev_position = body.base().prev_position;
    let dx = position.x - prev_position.x;
    let dz = position.z - prev_position.z;
    let travelled = (dx * dx + dz * dz).sqrt() as f32;

    let mut facing = body.render_yaw();
    if travelled > 0.05 {
        facing = (dz.atan2(dx) * 180.0 / PI) as f32 - 90.0;
    }

    body.set_render_yaw(body.render_yaw() + wrap_degrees(facing - body.render_yaw()) * 0.3);

    let mut offset = wrap_degrees(body.yaw() - body.render_yaw());
    offset = offset.clamp(-75.0, 75.0);
    body.set_render_yaw(body.yaw() - offset);
    if offset * offset > 2500.0 {
        body.set_render_yaw(body.render_yaw() + offset * 0.2);
    }

    while body.yaw() - body.prev_yaw() < -180.0 {
        body.set_prev_yaw(body.prev_yaw() - 360.0);
    }
    while body.yaw() - body.prev_yaw() >= 180.0 {
        body.set_prev_yaw(body.prev_yaw() + 360.0);
    }
    while body.render_yaw() - body.prev_render_yaw() < -180.0 {
        body.set_prev_render_yaw(body.prev_render_yaw() - 360.0);
    }
    while body.render_yaw() - body.prev_render_yaw() >= 180.0 {
        body.set_prev_render_yaw(body.prev_render_yaw() + 360.0);
    }
    while body.pitch() - body.prev_pitch() < -180.0 {
        body.set_prev_pitch(body.prev_pitch() - 360.0);
    }
    while body.pitch() - body.prev_pitch() >= 180.0 {
        body.set_prev_pitch(body.prev_pitch() + 360.0);
    }
}

const FALL_SOUND_PROBE_DEPTH: f64 = 0.2;
const FALL_SOUND_VOLUME_SCALE: f32 = 0.5;
const FALL_SOUND_PITCH_SCALE: f32 = 12.0 / 16.0;

/// Bridges the two `Sound` shims: `rosebed-block` carries the generated sound
/// key in a tuple struct (the historical `Sound.0` shape), while
/// `rosebed-world`'s asset shim has a named `key` field, and
/// `World::play_sound_effect` takes the latter. Both wrap the same
/// `rosebed-assets` registry key, so only the field shape has to be adapted.
fn world_sound(sound: rosebed_block::assets::Sound) -> rosebed_world::assets_shim::Sound {
    rosebed_world::assets_shim::Sound { key: sound.0 }
}

pub fn play_fall_sound<B: HasBase>(body: &B, world_map: &World) {
    let position = body.base().position;
    let x = floor_double(position.x);
    let y = floor_double(position.y - FALL_SOUND_PROBE_DEPTH);
    let z = floor_double(position.z);
    let landed_on = world_map.get_block(BlockPos::new(x, y, z));
    if landed_on == Block::air {
        return;
    }

    let step_sound = landed_on.step_sound();
    world_map.play_sound_effect(
        position,
        world_sound(step_sound.walk()),
        step_sound.volume() * FALL_SOUND_VOLUME_SCALE,
        step_sound.pitch() * FALL_SOUND_PITCH_SCALE,
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub blocked_x: bool,
    pub blocked_y: bool,
    pub blocked_z: bool,
}

pub const CAUGHT_FIRE_TICKS: i32 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireContact {
    None,
    Sizzled,
}

pub fn step_fire_contact(fire: &mut i32, resistance: i32, burning: bool, wet: bool) -> FireContact {
    if burning {
        if !wet {
            *fire += 1;
            if *fire == 0 {
                *fire = CAUGHT_FIRE_TICKS;
            }
        }
    } else if *fire <= 0 {
        *fire = -resistance;
    }

    if wet && *fire > 0 {
        *fire = -resistance;
        return FireContact::Sizzled;
    }
    FireContact::None
}

impl Entity {
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            on_ground: false,
            blocked_horizontally: false,
            in_water: false,
            in_web: false,
            sneaking: false,
            triggers_walking: true,
            distance_walked: 0.0,
            prev_distance_walked: 0.0,
            next_step_distance: 1,
            stepped_on: None,
            width,
            height,
            step_height: 0.0,
            y_size: 0.0,
            remote: None,
        }
    }

    pub fn bounding_box(&self) -> Aabb {
        let half = self.width / 2.0;
        Aabb::new(
            self.position.x - half,
            self.position.y,
            self.position.z - half,
            self.position.x + half,
            self.position.y + self.height,
            self.position.z + half,
        )
    }

    pub fn light_sample_position(&self) -> [i32; 3] {
        [
            floor_double(self.position.x),
            floor_double(self.position.y + self.height * 0.66),
            floor_double(self.position.z),
        ]
    }

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }

    pub fn update_water_state(&mut self, world_map: &World) {
        let Some(push) =
            physics::handle_water_movement(world_map, self.bounding_box().expand(0.0, -0.4, 0.0))
        else {
            self.in_water = false;
            return;
        };
        self.motion = self.motion.add(push);
        self.in_water = true;
    }

    pub fn is_on_ladder(&self, world_map: &World) -> bool {
        let x = floor_double(self.position.x);
        let y = floor_double(self.bounding_box().min_y);
        let z = floor_double(self.position.z);
        world_map.get_block(BlockPos::new(x, y, z)) == Block::ladder
    }

    pub fn is_offset_position_in_liquid(
        &self,
        world_map: &World,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> bool {
        physics::is_offset_position_in_liquid(world_map, self.bounding_box(), dx, dy, dz)
    }

    /// `move` is a Rust keyword, so the original name is kept with a raw
    /// identifier (`r#move`).
    pub fn r#move(&mut self, world_map: &World) -> Moved {
        self.move_among(world_map, &[])
    }

    pub fn move_among(&mut self, world_map: &World, obstacles: &[Aabb]) -> Moved {
        let before_x = self.position.x;
        let before_z = self.position.z;
        let mut dx = self.motion.x;
        let mut dy = self.motion.y;
        let mut dz = self.motion.z;
        if self.in_web {
            self.in_web = false;
            dx *= block::web_drag;
            dy *= block::web_vertical_drag;
            dz *= block::web_drag;
            self.motion = Vec3::ZERO;
        }

        let sneak_stepping = self.sneaking && self.on_ground;
        if sneak_stepping {
            let clamped = physics::clamp_to_ledge(world_map, self.bounding_box(), dx, dz);
            dx = clamped[0];
            dz = clamped[1];
        }

        self.y_size *= 0.4;
        let result = physics::move_entity_stepping(
            world_map,
            self.bounding_box(),
            dx,
            dy,
            dz,
            self.step_height,
            self.on_ground,
            sneak_stepping,
            self.y_size,
            obstacles,
        );
        self.y_size = result.y_size;

        self.position = Vec3::new(
            (result.aabb.min_x + result.aabb.max_x) / 2.0,
            result.aabb.min_y,
            (result.aabb.min_z + result.aabb.max_z) / 2.0,
        );

        let moved = Moved {
            dx: result.dx,
            dy: result.dy,
            dz: result.dz,
            blocked_x: dx != result.dx,
            blocked_y: dy != result.dy,
            blocked_z: dz != result.dz,
        };

        self.on_ground = moved.blocked_y && dy < 0.0;
        self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
        if moved.blocked_x {
            self.motion.x = 0.0;
        }
        if moved.blocked_y {
            self.motion.y = 0.0;
        }
        if moved.blocked_z {
            self.motion.z = 0.0;
        }

        if self.triggers_walking && !sneak_stepping {
            let walked_x = self.position.x - before_x;
            let walked_z = self.position.z - before_z;
            self.track_walking(world_map, walked_x, walked_z);
        }

        if physics::touches_block(world_map, self.bounding_box(), Block::web) {
            self.in_web = true;
        }

        let mut soul_sand =
            physics::count_touched_blocks(world_map, self.bounding_box(), Block::soul_sand);
        while soul_sand > 0 {
            self.motion.x *= block::soul_sand_drag;
            self.motion.z *= block::soul_sand_drag;
            soul_sand -= 1;
        }

        moved
    }

    fn track_walking(&mut self, world_map: &World, dx: f64, dz: f64) {
        self.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

        let x = floor_double(self.position.x);
        let y = floor_double(self.position.y - 0.2);
        let z = floor_double(self.position.z);
        let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == Block::fence {
            Block::fence
        } else {
            world_map.get_block(BlockPos::new(x, y, z))
        };
        if self.distance_walked <= self.next_step_distance as f32 || under == Block::air {
            return;
        }

        self.next_step_distance += 1;
        self.stepped_on = Some([x, y, z]);

        let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == Block::snow_layer;
        if !covered && under.material().is_liquid() {
            return;
        }

        let step_sound = if covered {
            Block::snow_layer.step_sound()
        } else {
            under.step_sound()
        };
        world_map.play_sound_effect(
            self.position,
            world_sound(step_sound.walk()),
            step_sound.volume() * 0.15,
            step_sound.pitch(),
        );
    }

    pub fn render_position(&self, partial_ticks: f32) -> Vec3 {
        self.prev_position.lerp(self.position, partial_ticks as f64)
    }
}

pub fn dismount_position(mount: &Entity) -> Vec3 {
    Vec3::new(
        mount.position.x,
        mount.position.y + mount.height,
        mount.position.z,
    )
}

#[cfg(test)]
mod tests {
    use rosebed_block::block::Block;

    use super::*;

    fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..rosebed_chunk::chunk::WIDTH as u32 {
            for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
        w
    }

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn landing_on_a_floor_grounds_the_entity_and_zeroes_its_vertical_motion() {
        let w = flat_world(1);

        let mut entity = Entity::init(Vec3::new(8.0, 1.05, 8.0), 0.6, 1.8);
        entity.motion.y = -0.5;
        let moved = entity.r#move(&w);

        assert!(entity.on_ground);
        assert!(moved.blocked_y);
        approx(0.0, entity.motion.y, 1.0e-9);
        approx(1.0, entity.position.y, 1.0e-9);
    }

    #[test]
    fn walking_on_soul_sand_damps_horizontal_motion_once_per_cell_touched() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::soul_sand);

        let mut entity = Entity::init(Vec3::new(8.5, 2.0 - 2.0 / 16.0, 8.5), 0.6, 1.8);
        entity.motion = Vec3::new(0.2, 0.0, 0.0);
        entity.r#move(&w);
        approx(0.08, entity.motion.x, 1.0e-9);

        w.set_block(BlockPos::new(9, 1, 8), Block::soul_sand);
        let mut straddling = Entity::init(Vec3::new(9.0, 2.0 - 2.0 / 16.0, 8.5), 0.6, 1.8);
        straddling.motion = Vec3::new(0.0, 0.0, 0.2);
        straddling.r#move(&w);
        approx(0.032, straddling.motion.z, 1.0e-9);
    }

    #[test]
    fn a_cobweb_caught_last_tick_throttles_the_next_move_and_drops_all_momentum() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::web);

        let mut entity = Entity::init(Vec3::new(8.5, 1.0, 8.5), 0.6, 1.8);
        entity.motion = Vec3::new(0.4, 0.0, 0.0);
        entity.r#move(&w);
        assert!(entity.in_web);
        approx(8.9, entity.position.x, 1.0e-9);

        entity.motion = Vec3::new(0.4, -0.4, 0.0);
        let caught = entity.r#move(&w);
        approx(0.1, caught.dx, 1.0e-9);
        approx(0.0, entity.motion.x, 1.0e-9);
        approx(0.0, entity.motion.z, 1.0e-9);
        assert!(entity.in_web);

        entity.position = Vec3::new(12.5, 1.0, 12.5);
        entity.motion = Vec3::new(0.4, 0.0, 0.0);
        let freed = entity.r#move(&w);
        assert!(!entity.in_web);
        approx(0.1, freed.dx, 1.0e-9);
    }

    #[test]
    fn a_cobweb_has_no_collision_box_to_stand_on() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::web);

        let mut entity = Entity::init(Vec3::new(8.5, 4.0, 8.5), 0.6, 1.8);
        entity.motion.y = -3.5;
        entity.r#move(&w);
        approx(1.0, entity.position.y, 1.0e-9);
        assert!(entity.on_ground);
    }

    #[test]
    fn a_ladder_is_only_underfoot_when_it_shares_the_cell_the_feet_stand_in() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::ladder);
        w.set_block_metadata(BlockPos::new(8, 1, 8), 4);

        let mut entity = Entity::init(Vec3::new(8.5, 1.0, 8.5), 0.6, 1.8);
        assert!(entity.is_on_ladder(&w));

        entity.position.y = 2.0;
        assert!(!entity.is_on_ladder(&w));

        entity.position = Vec3::new(9.5, 1.0, 8.5);
        assert!(!entity.is_on_ladder(&w));
    }

    #[test]
    fn unobstructed_movement_keeps_the_entity_off_the_ground() {
        let w = flat_world(0);

        let mut entity = Entity::init(Vec3::new(8.0, 50.0, 8.0), 0.6, 1.8);
        entity.motion = Vec3::new(0.1, -0.2, 0.3);
        let moved = entity.r#move(&w);

        assert!(!entity.on_ground);
        approx(-0.2, moved.dy, 1.0e-9);
        approx(49.8, entity.position.y, 1.0e-9);
    }

    #[test]
    fn an_entity_that_has_walked_far_enough_records_the_block_under_its_feet() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 0, 8), Block::farmland);

        let mut entity = Entity::init(Vec3::new(8.5, 1.0, 8.5), 0.6, 1.8);
        assert_eq!(entity.stepped_on, None);

        for _ in 0..10 {
            entity.position = Vec3::new(8.5, 1.0, 8.5);
            entity.motion = Vec3::new(0.2, 0.0, 0.0);
            entity.r#move(&w);
        }

        assert_eq!(entity.stepped_on, Some([8, 0, 8]));
    }

    #[test]
    fn an_entity_that_cannot_trigger_walking_never_records_a_step() {
        let w = flat_world(1);

        let mut entity = Entity::init(Vec3::new(8.5, 1.0, 8.5), 0.6, 1.8);
        entity.triggers_walking = false;

        for _ in 0..10 {
            entity.position = Vec3::new(8.5, 1.0, 8.5);
            entity.motion = Vec3::new(0.2, 0.0, 0.0);
            entity.r#move(&w);
        }

        assert_eq!(entity.distance_walked, 0.0);
        assert_eq!(entity.stepped_on, None);
    }

    #[test]
    fn a_sneaking_entity_on_the_ground_takes_no_step() {
        let w = flat_world(1);

        let mut entity = Entity::init(Vec3::new(8.5, 1.0, 8.5), 0.6, 1.8);

        for _ in 0..10 {
            entity.position = Vec3::new(8.5, 1.0, 8.5);
            entity.on_ground = true;
            entity.sneaking = true;
            entity.motion = Vec3::new(0.2, 0.0, 0.0);
            entity.r#move(&w);
        }

        assert_eq!(entity.distance_walked, 0.0);
        assert_eq!(entity.stepped_on, None);
    }
}
