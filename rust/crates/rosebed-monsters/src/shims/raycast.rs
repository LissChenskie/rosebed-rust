//! PORT-STUB: minimal stand-in for `src/game/raycast.zig`.
//!
//! `rosebed-game-physics::raycast` is the real port, but it casts against that
//! crate's own internal `World`/`Block` shims, not `rosebed-world::World`.
//!
//! A sampled voxel walk instead of exact AABB ray tests; it is enough to tell
//! "player behind a wall" from "player in the open".

use rosebed_core::math::Vec3;

use crate::shims::world::World;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub pos: rosebed_core::world::block_pos::BlockPos,
}

pub fn cast_collision(world_map: &World, from: Vec3, along: Vec3, reach: f64) -> Option<Hit> {
    let step = 0.1;
    let mut travelled = 0.0;
    while travelled <= reach {
        let at = Vec3::new(
            from.x + along.x * travelled,
            from.y + along.y * travelled,
            from.z + along.z * travelled,
        );
        let pos = rosebed_core::world::block_pos::BlockPos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        if world_map.get_block(pos).is_opaque_cube() {
            return Some(Hit { pos });
        }
        travelled += step;
    }
    None
}
