//! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.
//!
//! Only the fields and methods the three ported files reach are kept.

use rosebed_core::math::{Aabb, Vec3};

pub type Id = u32;
pub const NO_ID: Id = 0;

#[derive(Clone, Debug)]
pub struct Entity {
    pub id: Id,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub width: f64,
    pub height: f64,
    pub y_size: f64,
    pub on_ground: bool,
}

impl Entity {
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            width,
            height,
            y_size: 0.0,
            on_ground: false,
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
}
