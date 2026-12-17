//! Thin adapter onto the real `rosebed-pathfinder` port.
//!
//! `rosebed-pathfinder` is the port of `src/world/pathfinder.zig` and is driven
//! by `rosebed-world::World`, so its A* search can be used directly. Its `Path`
//! does not derive `Clone`/`Debug` while this crate's `Animal` does, so [`Path`]
//! is a tiny local wrapper adding those derives and the `Option`-returning
//! `position` the carried-over animal code expects.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_pathfinder::pathfinder;

use crate::shims::world::World;

pub use rosebed_pathfinder::pathfinder::Mob;

/// Adapter over the real A* path.
pub struct Path(pathfinder::Path);

impl Clone for Path {
    fn clone(&self) -> Path {
        Path(pathfinder::Path {
            points: self.0.points.clone(),
            index: self.0.index,
        })
    }
}

impl std::fmt::Debug for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Path")
            .field("points", &self.0.points)
            .field("index", &self.0.index)
            .finish()
    }
}

impl Path {
    pub fn position(&self, mob: Mob) -> Option<Vec3> {
        if self.0.is_finished() {
            return None;
        }
        Some(self.0.position(&mob))
    }

    pub fn increment_index(&mut self) {
        self.0.increment_index();
    }

    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }

    /// `Path.deinit` frees `points` in the Zig original; Rust's `Drop` does
    /// that automatically, so this only resets the wrapper for reuse.
    pub fn deinit(&mut self) {
        self.0.points.clear();
        self.0.index = 0;
    }
}

pub fn to_position(
    world_map: &World,
    mob: Mob,
    x: f64,
    y: f64,
    z: f64,
    range: f32,
) -> Option<Path> {
    pathfinder::to_position(world_map, &mob, x, y, z, range).map(Path)
}

pub fn to_block(world_map: &World, mob: Mob, target: BlockPos, range: f32) -> Option<Path> {
    pathfinder::to_block(world_map, &mob, target, range).map(Path)
}
