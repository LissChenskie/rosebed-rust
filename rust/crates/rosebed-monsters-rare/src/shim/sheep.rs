//! PORT-STUB: minimal local stand-in for `src/game/entity/Sheep.zig`.
//!
//! `Wolf.choosePrey` only reaches the embedded animal, so that is all the
//! shim carries.

use crate::shim::animal::Animal;
use rosebed_core::math::Vec3;

pub struct Sheep {
    pub animal: Animal,
}

impl Sheep {
    pub fn spawn(position: Vec3) -> Sheep {
        Sheep {
            animal: Animal::spawn(position, crate::shim::animal::Spec {
                width: 0.9,
                height: 1.3,
                ..crate::shim::animal::Spec::DEFAULT
            }),
        }
    }
}

impl crate::shim::entities::MobView for Sheep {
    const TYPE_ID: crate::shim::mob::Id = crate::shim::mob::sheep;
}
