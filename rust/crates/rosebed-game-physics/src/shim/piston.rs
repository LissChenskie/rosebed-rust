// PORT-STUB: subset of `src/world/piston.zig`.
//!
//! Only the `Moving` state and the render/displacement queries reached by
//! `physics.zig`'s `piston_moving` collision branch are extracted here. The
//! piston mechanics, NBT (de)serialization and world updates are not ported.

use super::block::{Block, Metadata, Side};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub stored: Block,
    pub stored_metadata: Metadata,
    pub facing: Side,
    pub extending: bool,
    pub progress: f32,
    pub prev_progress: f32,
}

impl Moving {
    pub fn offset_at(self, progress: f32) -> f32 {
        if self.extending {
            progress - 1.0
        } else {
            1.0 - progress
        }
    }

    pub fn offset(self, partial_ticks: f32) -> f32 {
        self.offset_at(self.render_progress(partial_ticks))
    }

    pub fn render_progress(self, partial_ticks: f32) -> f32 {
        let t = partial_ticks.min(1.0);
        self.prev_progress + (self.progress - self.prev_progress) * t
    }

    pub fn displacement(self, partial_ticks: f32) -> [f32; 3] {
        let along = self.offset(partial_ticks);
        let delta = self.facing.step();
        [
            along * delta[0] as f32,
            along * delta[1] as f32,
            along * delta[2] as f32,
        ]
    }
}
