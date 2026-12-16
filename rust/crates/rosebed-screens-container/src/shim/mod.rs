//! Local shims for the not-yet-ported dependencies of the container screens.
//!
//! Every module here stands in for a real Zig file and is marked
//! `PORT-STUB`. They exist so this crate can be built and tested on its own:
//! the crate depends only on `rosebed-core`.

pub mod atlas;
pub mod font;
pub mod game;
pub mod gl;
pub mod gui;
pub mod item_lighting;
pub mod mesh_builder;
pub mod mob_model;
pub mod shader;
pub mod textures;
pub mod world;
