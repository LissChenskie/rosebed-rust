//! PORT-STUB: minimal stand-in for `src/game/Player.zig`.
//!
//! Only the surface `spawner.zig` reaches is kept: the embedded base entity,
//! `anchorY` and `wakeUp`.

use rosebed_core::math::Vec3;

use super::entity::Entity;
use super::world::World;
use crate::shim::MobResult;

pub const HEIGHT: f64 = 1.8;
pub const EYE_HEIGHT: f64 = 1.62;
// PORT-STUB: the real sleep eye height comes from Player.zig's camera math.
const SLEEP_EYE_HEIGHT: f64 = 0.2;

#[derive(Clone, Debug)]
pub struct Player {
    pub base: Entity,
    pub sleeping: bool,
    pub bed: Option<[i32; 3]>,
    pub spawn_point: Option<[i32; 3]>,
}

impl Player {
    pub fn new(position: Vec3) -> Player {
        Player {
            base: Entity::init(position, 0.6, HEIGHT),
            sleeping: false,
            bed: None,
            spawn_point: None,
        }
    }

    pub fn anchor_y(&self) -> f64 {
        self.base.position.y
            + if self.sleeping {
                SLEEP_EYE_HEIGHT
            } else {
                EYE_HEIGHT
            }
    }

    /// PORT-STUB: the teleport and bed bookkeeping of the real `wakeUp` is
    /// not needed by these three files; only the flags are mirrored.
    pub fn wake_up(
        &mut self,
        _world_map: &mut World,
        immediately: bool,
        set_spawn: bool,
    ) -> MobResult<()> {
        self.sleeping = false;
        let _ = immediately;
        if set_spawn {
            self.spawn_point = self.bed;
        }
        Ok(())
    }
}
