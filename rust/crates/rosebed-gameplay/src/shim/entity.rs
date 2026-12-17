// PORT-STUB: subset of `src/game/Entity.zig`, covering the fields and helpers
// `explosion.zig` and `interact.zig` reach. `rosebed-entity` is the full port,
// but it is typed over `rosebed-world` and cannot be built here while the
// `rosebed-light` -> `rosebed-terrain` chain is broken.

use rosebed_core::math::{Aabb, Vec3};

pub type EntityId = u32;
pub const NO_ID: EntityId = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entity {
    pub id: EntityId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub width: f64,
    pub height: f64,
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
        }
    }

    pub fn bounding_box(self) -> Aabb {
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

    pub fn dismount_position(mount: Entity) -> Vec3 {
        Vec3::new(
            mount.position.x,
            mount.position.y + mount.height,
            mount.position.z,
        )
    }
}
