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
//!   ordinary ownership: [`shim::world::World`] owns its chunks and drops
//!   them, so the ported tests have no `deinit` call.
//!
//! `src/game/physics.zig`, `src/world/World.zig`, `src/world/block.zig` and
//! `src/world/fluid.zig` are not ported to Rust yet, so the smallest local
//! stand-ins live in [`shim`], each marked `// PORT-STUB:`.

use std::f64::consts::PI;

use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;

use shim::block::Block;
use shim::world::World;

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

pub fn play_fall_sound<B: HasBase>(body: &B, world_map: &World) {
    let position = body.base().position;
    let x = floor_double(position.x);
    let y = floor_double(position.y - FALL_SOUND_PROBE_DEPTH);
    let z = floor_double(position.z);
    let landed_on = world_map.get_block(BlockPos::new(x, y, z));
    if landed_on == Block::Air {
        return;
    }

    let step_sound = landed_on.step_sound();
    world_map.play_sound_effect(
        position,
        step_sound.walk(),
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
            shim::physics::handle_water_movement(world_map, self.bounding_box().expand(0.0, -0.4, 0.0))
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
        world_map.get_block(BlockPos::new(x, y, z)) == Block::Ladder
    }

    pub fn is_offset_position_in_liquid(
        &self,
        world_map: &World,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> bool {
        shim::physics::is_offset_position_in_liquid(world_map, self.bounding_box(), dx, dy, dz)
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
            dx *= shim::block::WEB_DRAG;
            dy *= shim::block::WEB_VERTICAL_DRAG;
            dz *= shim::block::WEB_DRAG;
            self.motion = Vec3::ZERO;
        }

        let sneak_stepping = self.sneaking && self.on_ground;
        if sneak_stepping {
            let clamped =
                shim::physics::clamp_to_ledge(world_map, self.bounding_box(), dx, dz);
            dx = clamped[0];
            dz = clamped[1];
        }

        self.y_size *= 0.4;
        let result = shim::physics::move_entity_stepping(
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

        if shim::physics::touches_block(world_map, self.bounding_box(), Block::Web) {
            self.in_web = true;
        }

        let mut soul_sand =
            shim::physics::count_touched_blocks(world_map, self.bounding_box(), Block::SoulSand);
        while soul_sand > 0 {
            self.motion.x *= shim::block::SOUL_SAND_DRAG;
            self.motion.z *= shim::block::SOUL_SAND_DRAG;
            soul_sand -= 1;
        }

        moved
    }

    fn track_walking(&mut self, world_map: &World, dx: f64, dz: f64) {
        self.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

        let x = floor_double(self.position.x);
        let y = floor_double(self.position.y - 0.2);
        let z = floor_double(self.position.z);
        let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == Block::Fence {
            Block::Fence
        } else {
            world_map.get_block(BlockPos::new(x, y, z))
        };
        if self.distance_walked <= self.next_step_distance as f32 || under == Block::Air {
            return;
        }

        self.next_step_distance += 1;
        self.stepped_on = Some([x, y, z]);

        let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == Block::SnowLayer;
        if !covered && under.material().is_liquid() {
            return;
        }

        let step_sound = if covered {
            Block::SnowLayer.step_sound()
        } else {
            under.step_sound()
        };
        world_map.play_sound_effect(
            self.position,
            step_sound.walk(),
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

// =====================================================================
// PORT-STUB shims for the not-yet-ported `world` and `physics` modules.
// =====================================================================

/// Minimal local stand-ins for the Zig modules `Entity.zig` imports.
///
/// The full ports live elsewhere (or are being ported in parallel), so this
/// module extracts only the pieces `Entity.zig` touches from
/// `src/world/block.zig`, `src/world/Chunk.zig`, `src/world/World.zig`,
/// `src/world/fluid.zig`, `src/world/testing.zig` and `src/game/physics.zig`.
pub mod shim {
    pub mod block {
        //! PORT-STUB: minimal stand-in for `src/world/block.zig`.
        //! Only the variants and properties `Entity.zig` can reach are kept,
        //! with their real ids.

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Block {
            #[default]
            Air = 0,
            Stone = 1,
            /// Stands for both `flowing_water` and `stationary_water`.
            Water = 8,
            Web = 30,
            Farmland = 60,
            Ladder = 65,
            SnowLayer = 78,
            Fence = 85,
            SoulSand = 88,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Material {
            Air,
            Rock,
            Ground,
            Sand,
            Wood,
            Plants,
            Snow,
            Circuits,
            Water,
            Web,
        }

        impl Material {
            pub fn blocks_grass(self) -> bool {
                // Subset of the original switch: `air`, `plants`, `snow` and
                // `circuits` do not block grass; everything here else does.
                !matches!(
                    self,
                    Material::Air | Material::Plants | Material::Snow | Material::Circuits
                )
            }

            pub fn is_liquid(self) -> bool {
                matches!(self, Material::Water)
            }

            pub fn is_solid(self) -> bool {
                self.blocks_grass() && !self.is_liquid()
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum Shape {
            Cube,
            Cross,
            Ladder,
            Partial(f32),
        }

        // PORT-STUB: stand-in for `assets.Sound`; only the key survives.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Sound {
            pub key: &'static str,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum StepSound {
            Powder,
            Wood,
            Gravel,
            Grass,
            Stone,
            Metal,
            Glass,
            Cloth,
            Sand,
        }

        impl StepSound {
            pub fn walk(self) -> Sound {
                let key = match self {
                    StepSound::Powder
                    | StepSound::Stone
                    | StepSound::Metal
                    | StepSound::Glass => "step.stone",
                    StepSound::Wood => "step.wood",
                    StepSound::Gravel => "step.gravel",
                    StepSound::Grass => "step.grass",
                    StepSound::Cloth => "step.cloth",
                    StepSound::Sand => "step.sand",
                };
                Sound { key }
            }

            pub fn volume(self) -> f32 {
                1.0
            }

            pub fn pitch(self) -> f32 {
                match self {
                    StepSound::Metal => 1.5,
                    _ => 1.0,
                }
            }
        }

        impl Block {
            pub fn material(self) -> Material {
                match self {
                    Block::Air => Material::Air,
                    Block::Stone => Material::Rock,
                    Block::Water => Material::Water,
                    Block::Web => Material::Web,
                    Block::Farmland => Material::Ground,
                    Block::Ladder => Material::Circuits,
                    Block::SnowLayer => Material::Snow,
                    Block::Fence => Material::Wood,
                    Block::SoulSand => Material::Sand,
                }
            }

            pub fn step_sound(self) -> StepSound {
                match self {
                    Block::Stone => StepSound::Stone,
                    Block::Ladder | Block::Fence => StepSound::Wood,
                    Block::Farmland => StepSound::Gravel,
                    Block::SnowLayer => StepSound::Cloth,
                    Block::SoulSand => StepSound::Sand,
                    _ => StepSound::Powder,
                }
            }

            pub fn shape(self) -> Shape {
                match self {
                    Block::Web => Shape::Cross,
                    Block::Ladder => Shape::Ladder,
                    Block::Farmland => Shape::Partial(15.0 / 16.0),
                    Block::SnowLayer => Shape::Partial(0.125),
                    _ => Shape::Cube,
                }
            }

            pub fn is_liquid(self) -> bool {
                self.material().is_liquid()
            }

            pub fn is_solid(self) -> bool {
                self.material().is_solid()
            }

            pub fn has_collision(self) -> bool {
                if self == Block::Web {
                    return false;
                }
                if self == Block::Ladder {
                    return true;
                }
                self.is_solid()
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Bounds {
            pub min: [f32; 3],
            pub max: [f32; 3],
        }

        pub const FULL_CUBE: Bounds = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };

        pub const SOUL_SAND_SINK: f32 = 2.0 / 16.0;

        pub const SOUL_SAND_COLLISION_BOUNDS: Bounds = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0 - SOUL_SAND_SINK, 1.0],
        };

        pub const FENCE_COLLISION_BOUNDS: Bounds = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.5, 1.0],
        };

        pub const LADDER_THICKNESS: f32 = 2.0 / 16.0;

        pub fn ladder_bounds(metadata: u8) -> Bounds {
            match metadata {
                2 => Bounds {
                    min: [0.0, 0.0, 1.0 - LADDER_THICKNESS],
                    max: [1.0, 1.0, 1.0],
                },
                3 => Bounds {
                    min: [0.0, 0.0, 0.0],
                    max: [1.0, 1.0, LADDER_THICKNESS],
                },
                4 => Bounds {
                    min: [1.0 - LADDER_THICKNESS, 0.0, 0.0],
                    max: [1.0, 1.0, 1.0],
                },
                5 => Bounds {
                    min: [0.0, 0.0, 0.0],
                    max: [LADDER_THICKNESS, 1.0, 1.0],
                },
                _ => FULL_CUBE,
            }
        }

        pub const SOUL_SAND_DRAG: f64 = 0.4;

        pub const WEB_DRAG: f64 = 0.25;
        pub const WEB_VERTICAL_DRAG: f64 = 0.05_f32 as f64;
    }

    pub mod fluid {
        //! PORT-STUB: minimal stand-in for `src/world/fluid.zig`.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::block_pos::BlockPos;

        use super::world::World;

        const FALLING: u8 = 8;

        pub fn percent_air(meta: u8) -> f32 {
            let level: u8 = if meta >= FALLING { 0 } else { meta };
            (level as u32 + 1) as f32 / 9.0
        }

        // PORT-STUB: `flowVector` needs the full fluid simulation (decay,
        // optimal directions). The shim world has no flowing water, so this
        // returns the still-water answer the real function gives for an
        // isolated source: a zero vector (normalized to zero).
        pub fn flow_vector(_world_map: &World, _pos: BlockPos) -> Vec3 {
            Vec3::ZERO
        }
    }

    pub mod world {
        //! PORT-STUB: minimal stand-in for `src/world/World.zig`,
        //! `src/world/Chunk.zig` and `src/world/testing.zig`.

        use std::collections::HashMap;

        use rosebed_core::math::Vec3;
        use rosebed_core::world::block_pos::BlockPos;

        use super::block::{Block, Sound};

        #[derive(Clone)]
        pub struct Chunk {
            pub x: i32,
            pub z: i32,
            blocks: Vec<Block>,
            metadata: Vec<u8>,
            pub modified: bool,
        }

        impl Chunk {
            pub const WIDTH: i32 = 16;
            pub const HEIGHT: i32 = 128;
            pub const VOLUME: usize = (Self::WIDTH * Self::HEIGHT * Self::WIDTH) as usize;

            pub fn new(x: i32, z: i32) -> Chunk {
                Chunk {
                    x,
                    z,
                    blocks: vec![Block::Air; Self::VOLUME],
                    metadata: vec![0; Self::VOLUME],
                    modified: false,
                }
            }

            fn block_index(x: u32, y: u32, z: u32) -> usize {
                ((x << 11) | (z << 7) | y) as usize
            }

            pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
                self.blocks[Self::block_index(x, y, z)]
            }

            pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
                self.blocks[Self::block_index(x, y, z)] = id;
                self.modified = true;
            }

            pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
                self.metadata[Self::block_index(x, y, z)]
            }

            pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
                self.metadata[Self::block_index(x, y, z)] = value & 0x0F;
                self.modified = true;
            }
        }

        pub struct World {
            chunks: HashMap<(i32, i32), Chunk>,
        }

        impl Default for World {
            fn default() -> World {
                World::init()
            }
        }

        impl World {
            pub fn init() -> World {
                World {
                    chunks: HashMap::new(),
                }
            }

            pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
                self.chunks.get(&(chunk_x, chunk_z))
            }

            pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
                self.chunks
                    .entry((chunk_x, chunk_z))
                    .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
            }

            pub fn get_block(&self, pos: BlockPos) -> Block {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return Block::Air;
                }
                let chunk = match self.get_chunk(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                ) {
                    Some(chunk) => chunk,
                    None => return Block::Air,
                };
                chunk.get_block(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                )
            }

            pub fn set_block(&mut self, pos: BlockPos, id: Block) {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return;
                }
                let chunk = match self.chunks.get_mut(&(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                )) {
                    Some(chunk) => chunk,
                    None => return,
                };
                chunk.set_block(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                    id,
                );
            }

            pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return 0;
                }
                let chunk = match self.get_chunk(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                ) {
                    Some(chunk) => chunk,
                    None => return 0,
                };
                chunk.get_block_metadata(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                )
            }

            pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return;
                }
                let chunk = match self.chunks.get_mut(&(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                )) {
                    Some(chunk) => chunk,
                    None => return,
                };
                chunk.set_block_metadata(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                    value,
                );
            }

            pub fn chunks_exist(
                &self,
                min_x: i32,
                min_y: i32,
                min_z: i32,
                max_x: i32,
                max_y: i32,
                max_z: i32,
            ) -> bool {
                if max_y < 0 || min_y >= Chunk::HEIGHT {
                    return false;
                }
                let width = Chunk::WIDTH;
                let mut chunk_x = min_x.div_euclid(width);
                while chunk_x <= max_x.div_euclid(width) {
                    let mut chunk_z = min_z.div_euclid(width);
                    while chunk_z <= max_z.div_euclid(width) {
                        if self.get_chunk(chunk_x, chunk_z).is_none() {
                            return false;
                        }
                        chunk_z += 1;
                    }
                    chunk_x += 1;
                }
                true
            }

            /// PORT-STUB: `World.playSoundEffect` forwards to an optional
            /// sound sink. The shim world has no sink (like `flatWorld`), so
            /// the call is a no-op, exactly as in the original.
            pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}
        }

        pub mod testing {
            //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

            use super::{Chunk, World};
            use crate::entity::shim::block::Block;

            pub fn flat_world(floor_height: u32) -> World {
                let mut w = World::init();
                let chunk = w.create_chunk(0, 0);
                for x in 0..(Chunk::WIDTH as u32) {
                    for z in 0..(Chunk::WIDTH as u32) {
                        let mut y = 0u32;
                        while y < floor_height {
                            chunk.set_block(x, y, z, Block::Stone);
                            y += 1;
                        }
                    }
                }
                w
            }
        }
    }

    pub mod physics {
        //! PORT-STUB: minimal stand-in for `src/game/physics.zig`. Only the
        //! functions `Entity.zig` calls are ported, preserving the original
        //! movement order (y, then x, then z; step retry after a plain move).

        use rosebed_core::math::util::floor_double;
        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::block_pos::BlockPos;

        use super::block::{self, Block, Bounds, Shape};
        use super::fluid;
        use super::world::{Chunk, World};

        const MAX_COLLIDING_BOXES: usize = 64;

        fn empty_box() -> Aabb {
            Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        }

        fn offset_box(bounds: Bounds, pos: BlockPos) -> Aabb {
            let fx = pos.x as f64;
            let fy = pos.y as f64;
            let fz = pos.z as f64;
            Aabb::new(
                fx + bounds.min[0] as f64,
                fy + bounds.min[1] as f64,
                fz + bounds.min[2] as f64,
                fx + bounds.max[0] as f64,
                fy + bounds.max[1] as f64,
                fz + bounds.max[2] as f64,
            )
        }

        fn block_boxes(
            world_map: &World,
            id: Block,
            pos: BlockPos,
            out: &mut [Aabb; 2],
        ) -> usize {
            if id == Block::SoulSand {
                out[0] = offset_box(block::SOUL_SAND_COLLISION_BOUNDS, pos);
                return 1;
            }

            if id == Block::Fence {
                out[0] = offset_box(block::FENCE_COLLISION_BOUNDS, pos);
                return 1;
            }

            if id == Block::Farmland {
                out[0] = offset_box(block::FULL_CUBE, pos);
                return 1;
            }

            let bounds = match id.shape() {
                Shape::Ladder => block::ladder_bounds(world_map.get_block_metadata(pos)),
                Shape::Partial(height) => Bounds {
                    min: [0.0, 0.0, 0.0],
                    max: [1.0, height, 1.0],
                },
                _ => block::FULL_CUBE,
            };
            out[0] = offset_box(bounds, pos);
            1
        }

        fn colliding_boxes(
            world_map: &World,
            query: Aabb,
            out: &mut [Aabb; MAX_COLLIDING_BOXES],
        ) -> usize {
            let min_x = floor_double(query.min_x);
            let max_x = floor_double(query.max_x);
            let min_y = (floor_double(query.min_y) - 1).clamp(0, Chunk::HEIGHT - 1);
            let max_y = floor_double(query.max_y).clamp(0, Chunk::HEIGHT - 1);
            let min_z = floor_double(query.min_z);
            let max_z = floor_double(query.max_z);

            let mut count = 0usize;
            for x in min_x..=max_x {
                for y in min_y..=max_y {
                    for z in min_z..=max_z {
                        let id = world_map.get_block(BlockPos::new(x, y, z));
                        if !id.has_collision() {
                            continue;
                        }
                        let mut boxes = [empty_box(); 2];
                        let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                        for b in &boxes[..emitted] {
                            if count == MAX_COLLIDING_BOXES {
                                break;
                            }
                            out[count] = *b;
                            count += 1;
                        }
                    }
                }
            }
            count
        }

        const LEDGE_STEP: f64 = 0.05;

        fn shave_toward_ledge(
            world_map: &World,
            aabb: Aabb,
            axis_dx: f64,
            axis_dz: f64,
            amount_in: f64,
        ) -> f64 {
            let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
            let mut amount = amount_in;
            while amount != 0.0 {
                let probe = aabb.offset(axis_dx * amount, -1.0, axis_dz * amount);
                if colliding_boxes(world_map, probe, &mut box_buf) != 0 {
                    break;
                }
                if amount < LEDGE_STEP && amount >= -LEDGE_STEP {
                    amount = 0.0;
                } else if amount > 0.0 {
                    amount -= LEDGE_STEP;
                } else {
                    amount += LEDGE_STEP;
                }
            }
            amount
        }

        pub fn clamp_to_ledge(world_map: &World, aabb: Aabb, dx: f64, dz: f64) -> [f64; 2] {
            [
                shave_toward_ledge(world_map, aabb, 1.0, 0.0, dx),
                shave_toward_ledge(world_map, aabb, 0.0, 1.0, dz),
            ]
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct MoveResult {
            pub aabb: Aabb,
            pub dx: f64,
            pub dy: f64,
            pub dz: f64,
        }

        pub fn move_entity_among(
            world_map: &World,
            aabb: Aabb,
            dx: f64,
            dy: f64,
            dz: f64,
            obstacles: &[Aabb],
        ) -> MoveResult {
            let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
            let broad = aabb.add_coord(dx, dy, dz);
            let count = colliding_boxes(world_map, broad, &mut box_buf);
            let boxes = &box_buf[..count];

            let mut result = aabb;

            let mut moved_y = dy;
            for b in boxes {
                moved_y = b.calculate_y_offset(result, moved_y);
            }
            for b in obstacles {
                if b.intersects(broad) {
                    moved_y = b.calculate_y_offset(result, moved_y);
                }
            }
            result = result.offset(0.0, moved_y, 0.0);

            let mut moved_x = dx;
            for b in boxes {
                moved_x = b.calculate_x_offset(result, moved_x);
            }
            for b in obstacles {
                if b.intersects(broad) {
                    moved_x = b.calculate_x_offset(result, moved_x);
                }
            }
            result = result.offset(moved_x, 0.0, 0.0);

            let mut moved_z = dz;
            for b in boxes {
                moved_z = b.calculate_z_offset(result, moved_z);
            }
            for b in obstacles {
                if b.intersects(broad) {
                    moved_z = b.calculate_z_offset(result, moved_z);
                }
            }
            result = result.offset(0.0, 0.0, moved_z);

            MoveResult {
                aabb: result,
                dx: moved_x,
                dy: moved_y,
                dz: moved_z,
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct StepResult {
            pub aabb: Aabb,
            pub dx: f64,
            pub dy: f64,
            pub dz: f64,
            pub y_size: f64,
        }

        const STEP_LOCK: f64 = 0.05;

        #[allow(clippy::too_many_arguments)]
        pub fn move_entity_stepping(
            world_map: &World,
            aabb: Aabb,
            dx: f64,
            dy: f64,
            dz: f64,
            step_height: f64,
            on_ground: bool,
            sneaking: bool,
            y_size: f64,
            obstacles: &[Aabb],
        ) -> StepResult {
            let plain = move_entity_among(world_map, aabb, dx, dy, dz, obstacles);
            let flat = StepResult {
                aabb: plain.aabb,
                dx: plain.dx,
                dy: plain.dy,
                dz: plain.dz,
                y_size,
            };

            let landed = on_ground || (dy != plain.dy && dy < 0.0);
            let unlocked = sneaking || y_size < STEP_LOCK;
            let obstructed = dx != plain.dx || dz != plain.dz;
            if step_height <= 0.0 || !landed || !unlocked || !obstructed {
                return flat;
            }

            let raised = move_entity_among(world_map, aabb, dx, step_height, dz, obstacles);
            let settled = move_entity_among(world_map, raised.aabb, 0.0, -step_height, 0.0, obstacles);

            if plain.dx * plain.dx + plain.dz * plain.dz
                >= raised.dx * raised.dx + raised.dz * raised.dz
            {
                return flat;
            }

            let mut stepped_y_size = y_size;
            let overhang = settled.aabb.min_y - settled.aabb.min_y.trunc();
            if overhang > 0.0 {
                stepped_y_size += overhang + 0.01;
            }

            StepResult {
                aabb: settled.aabb,
                dx: raised.dx,
                dy: settled.dy,
                dz: raised.dz,
                y_size: stepped_y_size,
            }
        }

        const FLOW_ACCELERATION: f64 = 0.014;

        fn fluid_surface(world_map: &World, pos: BlockPos) -> f64 {
            let air = fluid::percent_air(world_map.get_block_metadata(pos));
            (pos.y + 1) as f64 - air as f64
        }

        pub fn handle_water_movement(world_map: &World, bounding_box: Aabb) -> Option<Vec3> {
            let query = bounding_box.contract(0.001, 0.001, 0.001);
            let min_x = floor_double(query.min_x);
            let max_x = floor_double(query.max_x + 1.0);
            let min_y = floor_double(query.min_y);
            let max_y = floor_double(query.max_y + 1.0);
            let min_z = floor_double(query.min_z);
            let max_z = floor_double(query.max_z + 1.0);

            if !world_map.chunks_exist(min_x, min_y, min_z, max_x, max_y, max_z) {
                return None;
            }

            let mut touching = false;
            let mut flow = Vec3::ZERO;

            for x in min_x..max_x {
                for y in min_y..max_y {
                    for z in min_z..max_z {
                        if world_map.get_block(BlockPos::new(x, y, z)).material()
                            != block::Material::Water
                        {
                            continue;
                        }
                        if (max_y as f64) < fluid_surface(world_map, BlockPos::new(x, y, z)) {
                            continue;
                        }
                        touching = true;
                        flow = flow.add(fluid::flow_vector(world_map, BlockPos::new(x, y, z)));
                    }
                }
            }

            if !touching {
                return None;
            }
            if flow.length() <= 0.0 {
                return Some(Vec3::ZERO);
            }
            Some(flow.normalize().scale(FLOW_ACCELERATION))
        }

        pub const COLLIDED_INSET: f64 = 0.001;

        pub struct TouchedCells {
            pub min: [i32; 3],
            pub max: [i32; 3],
            pub cursor: [i32; 3],
            pub exhausted: bool,
        }

        impl TouchedCells {
            pub fn next(&mut self) -> Option<[i32; 3]> {
                if self.exhausted {
                    return None;
                }
                let cell = self.cursor;
                self.cursor[2] += 1;
                if self.cursor[2] > self.max[2] {
                    self.cursor[2] = self.min[2];
                    self.cursor[1] += 1;
                    if self.cursor[1] > self.max[1] {
                        self.cursor[1] = self.min[1];
                        self.cursor[0] += 1;
                        if self.cursor[0] > self.max[0] {
                            self.exhausted = true;
                        }
                    }
                }
                Some(cell)
            }
        }

        pub fn touched_cells(box_: Aabb) -> TouchedCells {
            let min: [i32; 3] = [
                floor_double(box_.min_x + COLLIDED_INSET),
                floor_double(box_.min_y + COLLIDED_INSET),
                floor_double(box_.min_z + COLLIDED_INSET),
            ];
            let max: [i32; 3] = [
                floor_double(box_.max_x - COLLIDED_INSET),
                floor_double(box_.max_y - COLLIDED_INSET),
                floor_double(box_.max_z - COLLIDED_INSET),
            ];
            TouchedCells {
                min,
                max,
                cursor: min,
                exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
            }
        }

        pub fn count_touched_blocks(world_map: &World, box_: Aabb, id: Block) -> u32 {
            let mut cells = touched_cells(box_);
            if !world_map.chunks_exist(
                cells.min[0],
                cells.min[1],
                cells.min[2],
                cells.max[0],
                cells.max[1],
                cells.max[2],
            ) {
                return 0;
            }

            let mut count = 0u32;
            while let Some(cell) = cells.next() {
                if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
                    count += 1;
                }
            }
            count
        }

        pub fn touches_block(world_map: &World, box_: Aabb, id: Block) -> bool {
            count_touched_blocks(world_map, box_, id) > 0
        }

        pub fn is_any_liquid(world_map: &World, box_: Aabb) -> bool {
            let mut min_x = floor_double(box_.min_x);
            let mut min_y = floor_double(box_.min_y);
            let mut min_z = floor_double(box_.min_z);
            let max_x = floor_double(box_.max_x + 1.0);
            let max_y = floor_double(box_.max_y + 1.0);
            let max_z = floor_double(box_.max_z + 1.0);

            if box_.min_x < 0.0 {
                min_x -= 1;
            }
            if box_.min_y < 0.0 {
                min_y -= 1;
            }
            if box_.min_z < 0.0 {
                min_z -= 1;
            }

            for x in min_x..max_x {
                for y in min_y..max_y {
                    for z in min_z..max_z {
                        if world_map.get_block(BlockPos::new(x, y, z)).is_liquid() {
                            return true;
                        }
                    }
                }
            }
            false
        }

        pub fn is_offset_position_in_liquid(
            world_map: &World,
            box_: Aabb,
            dx: f64,
            dy: f64,
            dz: f64,
        ) -> bool {
            let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
            let offset = box_.offset(dx, dy, dz);
            let count = colliding_boxes(world_map, offset, &mut box_buf);
            for candidate in &box_buf[..count] {
                if candidate.intersects(offset) {
                    return false;
                }
            }
            !is_any_liquid(world_map, offset)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shim::block::Block;
    use super::shim::world::testing::flat_world;
    use super::*;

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
        w.set_block(BlockPos::new(8, 1, 8), Block::SoulSand);

        let mut entity = Entity::init(Vec3::new(8.5, 2.0 - 2.0 / 16.0, 8.5), 0.6, 1.8);
        entity.motion = Vec3::new(0.2, 0.0, 0.0);
        entity.r#move(&w);
        approx(0.08, entity.motion.x, 1.0e-9);

        w.set_block(BlockPos::new(9, 1, 8), Block::SoulSand);
        let mut straddling = Entity::init(Vec3::new(9.0, 2.0 - 2.0 / 16.0, 8.5), 0.6, 1.8);
        straddling.motion = Vec3::new(0.0, 0.0, 0.2);
        straddling.r#move(&w);
        approx(0.032, straddling.motion.z, 1.0e-9);
    }

    #[test]
    fn a_cobweb_caught_last_tick_throttles_the_next_move_and_drops_all_momentum() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::Web);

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
        w.set_block(BlockPos::new(8, 1, 8), Block::Web);

        let mut entity = Entity::init(Vec3::new(8.5, 4.0, 8.5), 0.6, 1.8);
        entity.motion.y = -3.5;
        entity.r#move(&w);
        approx(1.0, entity.position.y, 1.0e-9);
        assert!(entity.on_ground);
    }

    #[test]
    fn a_ladder_is_only_underfoot_when_it_shares_the_cell_the_feet_stand_in() {
        let mut w = flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), Block::Ladder);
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
        w.set_block(BlockPos::new(8, 0, 8), Block::Farmland);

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
