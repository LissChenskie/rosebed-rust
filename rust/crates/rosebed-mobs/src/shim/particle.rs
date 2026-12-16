//! Adapter onto the real `rosebed-entity-fx` particles.
//!
//! The ported particle constructors live in `rosebed_entity_fx::particle`;
//! nothing is shimmed here any more.

pub use rosebed_entity_fx::particle::{Kind, Particle, spawn_explode, spawn_flame, spawn_smoke};
