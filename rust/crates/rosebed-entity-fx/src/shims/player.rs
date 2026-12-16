// PORT-STUB: `src/game/Player.zig` - only the state the effects read from an
// angler: its base entity, view angles, eye height and collision size.
#![allow(dead_code)]

use rosebed_core::math::Vec3;

use super::entity::Entity;

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub y_size: f64,
}

impl Player {
    pub const WIDTH: f64 = 0.6;
    pub const HEIGHT: f64 = 1.8;
    pub const EYE_HEIGHT: f64 = 1.62;
    pub const STEP_HEIGHT: f64 = 0.5;

    pub fn spawn(position: Vec3) -> Player {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.step_height = Self::STEP_HEIGHT;
        Player {
            base,
            ..Player::default()
        }
    }
}
