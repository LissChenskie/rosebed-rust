//! Thin adapter over the real `rosebed-entity` port.
//!
//! `Entity` and its helpers come straight from `rosebed-entity`. The
//! world-coupled methods the monster code reaches (`update_water_state`,
//! `is_on_ladder`, `r#move`) are real `Entity` methods too: `rosebed-entity`
//! depends on `rosebed-world`, so they already take `rosebed-world::World`.

pub use rosebed_entity::entity::{
    CAUGHT_FIRE_TICKS, Entity, FireContact, HasBase, Id, Moved, NO_ID, RenderYawBody,
    step_fire_contact, update_render_yaw, wrap_degrees,
};
