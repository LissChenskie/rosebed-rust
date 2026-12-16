//! PORT-STUB: local stand-ins for the rosebed modules these six monsters
//! import but which are not ported into `rosebed-core` yet.
//!
//! Each submodule documents exactly what it covers and every reduced spot is
//! marked `PORT-STUB:`.

pub mod assets;
pub mod animal;
pub mod entities;
pub mod gpa;
pub mod mob;
pub mod monster;
pub mod physics;
pub mod player;
pub mod raycast;
pub mod sheep;
pub mod world;
pub mod zombie;

pub use gpa::Gpa;

pub type AnyError = Box<dyn std::error::Error + Send + Sync + 'static>;
pub type AnyResult<T> = Result<T, AnyError>;
