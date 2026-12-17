//! Adapter over the real `rosebed-animals` port of `src/game/entity/Sheep.zig`.
//!
//! `rosebed-animals::sheep::Sheep` embeds the real
//! `rosebed-animal::animal::Animal` as its first field (it is `#[repr(C)]`),
//! so the wolf's prey scan can iterate it directly.

pub use rosebed_animals::sheep::Sheep;

impl crate::shim::entities::MobView for Sheep {
    const TYPE_ID: crate::shim::mob::Id = crate::shim::mob::sheep;
}
