//! The world-bound half of `src/game/Entity.zig`, kept as a thin adapter.
//!
//! `rosebed-entity` ports the `Entity` data model, `Remote`, the `anytype`
//! helpers (`stepRemote`, `updateRenderYaw`, `playFallSound`) and the movement
//! traits. Its `Entity` methods that walk the world (`updateWaterState`,
//! `isOnLadder`, `isOffsetPositionInLiquid`, `move`, `moveAmong`) are bound to
//! the crate's embedded `shim::world::World`/`shim::block::Block`, which are
//! not the player's world adapter or `rosebed-block`.
//!
//! PORT-STUB: this module supplies those five methods for the player's
//! [`World`] as an extension trait, with the same bodies the player shim had.

use rosebed_block::block;
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_entity::entity::{Entity, HasBase, Moved};

use crate::shims::assets;
use crate::shims::physics;
use crate::shims::world::World;

/// The `World`-taking methods of `Entity`, re-bound to the player's world
/// adapter (the real crate's inherent methods take its own shim world).
pub trait EntityExt {
    fn update_water_state_in(&mut self, world_map: &World);
    fn is_on_ladder_in(&self, world_map: &World) -> bool;
    fn is_offset_position_in_liquid_in(&self, world_map: &World, dx: f64, dy: f64, dz: f64)
    -> bool;
    fn player_move(&mut self, world_map: &World) -> Moved;
    fn player_move_among(&mut self, world_map: &World, obstacles: &[Aabb]) -> Moved;
}

impl EntityExt for Entity {
    fn update_water_state_in(&mut self, world_map: &World) {
        let Some(push) =
            physics::handle_water_movement(world_map, self.bounding_box().expand(0.0, -0.4, 0.0))
        else {
            self.in_water = false;
            return;
        };
        self.motion = self.motion.add(push);
        self.in_water = true;
    }

    fn is_on_ladder_in(&self, world_map: &World) -> bool {
        let x = floor_double(self.position.x);
        let y = floor_double(self.bounding_box().min_y);
        let z = floor_double(self.position.z);
        world_map.get_block(BlockPos::new(x, y, z)) == block::Block::ladder
    }

    fn is_offset_position_in_liquid_in(
        &self,
        world_map: &World,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> bool {
        physics::is_offset_position_in_liquid(world_map, self.bounding_box(), dx, dy, dz)
    }

    fn player_move(&mut self, world_map: &World) -> Moved {
        self.player_move_among(world_map, &[])
    }

    fn player_move_among(&mut self, world_map: &World, obstacles: &[Aabb]) -> Moved {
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
            track_walking(self, world_map, walked_x, walked_z);
        }

        if physics::touches_block(world_map, self.bounding_box(), block::Block::web) {
            self.in_web = true;
        }

        let mut soul_sand =
            physics::count_touched_blocks(world_map, self.bounding_box(), block::Block::soul_sand);
        while soul_sand > 0 {
            self.motion.x *= block::soul_sand_drag;
            self.motion.z *= block::soul_sand_drag;
            soul_sand -= 1;
        }

        moved
    }
}

fn track_walking(entity: &mut Entity, world_map: &World, dx: f64, dz: f64) {
    entity.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

    let x = floor_double(entity.position.x);
    let y = floor_double(entity.position.y - 0.2);
    let z = floor_double(entity.position.z);
    let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == block::Block::fence {
        block::Block::fence
    } else {
        world_map.get_block(BlockPos::new(x, y, z))
    };
    if entity.distance_walked <= entity.next_step_distance as f32 || under == block::Block::air {
        return;
    }

    entity.next_step_distance += 1;
    entity.stepped_on = Some([x, y, z]);

    let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == block::Block::snow_layer;
    if !covered && under.material().is_liquid() {
        return;
    }

    let step_sound = if covered {
        block::Block::snow_layer.step_sound()
    } else {
        under.step_sound()
    };
    world_map.play_sound_effect(
        entity.position,
        assets::from_block(step_sound.walk()),
        step_sound.volume() * 0.15,
        step_sound.pitch(),
    );
}

const FALL_SOUND_PROBE_DEPTH: f64 = 0.2;
const FALL_SOUND_VOLUME_SCALE: f32 = 0.5;
const FALL_SOUND_PITCH_SCALE: f32 = 12.0 / 16.0;

/// PORT-STUB: `Entity.playFallSound` for the player's world adapter (the real
/// one in `rosebed-entity` takes that crate's shim world).
pub fn play_fall_sound<B: HasBase>(body: &B, world_map: &World) {
    let position = body.base().position;
    let x = floor_double(position.x);
    let y = floor_double(position.y - FALL_SOUND_PROBE_DEPTH);
    let z = floor_double(position.z);
    let landed_on = world_map.get_block(BlockPos::new(x, y, z));
    if landed_on == block::Block::air {
        return;
    }

    let step_sound = landed_on.step_sound();
    world_map.play_sound_effect(
        position,
        assets::from_block(step_sound.walk()),
        step_sound.volume() * FALL_SOUND_VOLUME_SCALE,
        step_sound.pitch() * FALL_SOUND_PITCH_SCALE,
    );
}
