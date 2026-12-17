// PORT-STUB: subset of `src/game/Player.zig`, covering the fields and helpers
// `explosion.zig` and `interact.zig` reach. `rosebed-player` is the full port,
// but it is typed over `rosebed-world` and cannot be built here while the
// `rosebed-light` -> `rosebed-terrain` chain is broken.

use rosebed_core::math::Vec3;

use crate::shim::entity::{Entity, EntityId, NO_ID};
use crate::shim::inventory::Inventory;
use crate::shim::world::World;

pub const WIDTH: f64 = 0.6;
pub const HEIGHT: f64 = 1.8;
pub const EYE_HEIGHT: f64 = 1.62;
pub const MAX_HEALTH: i32 = 20;

#[derive(Clone, Debug)]
pub struct Player {
    pub base: Entity,
    pub riding: EntityId,
    pub yaw: f32,
    pub pitch: f32,
    pub health: i32,
    pub inventory: Inventory,
    pub name: String,
    pub y_size: f64,
}

impl Player {
    pub fn spawn(position: Vec3) -> Player {
        Player {
            base: Entity::init(position, WIDTH, HEIGHT),
            riding: NO_ID,
            yaw: 0.0,
            pitch: 0.0,
            health: MAX_HEALTH,
            inventory: Inventory::default(),
            name: String::new(),
            y_size: 0.0,
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + EYE_HEIGHT - self.y_size,
            self.base.position.z,
        )
    }

    pub fn look_vector(&self) -> [f32; 3] {
        let yaw_rad = self.yaw * std::f32::consts::PI / 180.0;
        let pitch_rad = self.pitch * std::f32::consts::PI / 180.0;
        [
            -yaw_rad.sin() * pitch_rad.cos(),
            -pitch_rad.sin(),
            yaw_rad.cos() * pitch_rad.cos(),
        ]
    }

    /// PORT-STUB: the full damage pipeline (armor, hurt resistance, knockback,
    /// sounds) lives in `rosebed-player`, which is typed over `rosebed-world`
    /// and builds only once the `rosebed-terrain` chain compiles; this keeps
    /// the health effect.
    pub fn hurt(&mut self, _world_map: &World, amount: i32) {
        if self.health <= 0 || amount == 0 {
            return;
        }
        self.health = (self.health - amount).max(0);
    }

    pub fn heal(&mut self, amount: i32) {
        if self.health <= 0 {
            return;
        }
        self.health = MAX_HEALTH.min(self.health + amount);
    }
}
