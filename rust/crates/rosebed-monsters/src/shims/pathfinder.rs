//! PORT-STUB: minimal stand-in for `src/world/pathfinder.zig`.
//!
//! `rosebed-pathfinder` is the real A* port, but `to_position`/`to_block` take
//! that crate's own internal `World`/`Block` shims (it cannot name
//! `rosebed-world::World`), so it cannot be driven from this crate. Its `Path`
//! also lacks the `Clone`/`Debug` derives this crate's `Animal` needs.
//!
//! The search is replaced by a straight-line path to the requested point.
//! That is enough for the shimmed chase code to walk a mob toward its target
//! across open ground.

use rosebed_core::math::Vec3;

use crate::shims::world::World;

#[derive(Clone, Copy, Debug)]
pub struct Mob {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Path {
    positions: Vec<Vec3>,
    index: usize,
}

impl Path {
    pub fn position(&self, _mob: Mob) -> Option<Vec3> {
        self.positions.get(self.index).copied()
    }

    pub fn increment_index(&mut self) {
        self.index += 1;
    }

    pub fn is_finished(&self) -> bool {
        self.index >= self.positions.len()
    }

    pub fn deinit(&mut self) {
        self.positions.clear();
    }
}

pub fn to_position(
    _world_map: &World,
    _mob: Mob,
    x: f64,
    y: f64,
    z: f64,
    _range: f32,
) -> Option<Path> {
    Some(Path {
        positions: vec![Vec3::new(x, y, z)],
        index: 0,
    })
}

pub fn to_block(
    _world_map: &World,
    _mob: Mob,
    target: rosebed_core::world::block_pos::BlockPos,
    _range: f32,
) -> Option<Path> {
    Some(Path {
        positions: vec![target.to_vec3()],
        index: 0,
    })
}
