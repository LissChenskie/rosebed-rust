//! PORT-STUB: minimal stand-in for `src/game/`.
//!
//! The pieces the menu screens read: the achievement table, the achievement
//! tally in `Stats`, the display settings and the item stack type.

pub mod achievements;
pub mod inventory;
pub mod settings;
pub mod stats;

pub use settings::Settings;
