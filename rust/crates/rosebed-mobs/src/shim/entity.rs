//! Adapter onto the real `rosebed-entity` base entity.
//!
//! The ported `Entity` lives in `rosebed_entity::entity`; nothing is shimmed
//! here any more.

pub use rosebed_entity::entity::{Entity, HasBase, Id, NO_ID, Remote, RemoteBody, RenderYawBody};
