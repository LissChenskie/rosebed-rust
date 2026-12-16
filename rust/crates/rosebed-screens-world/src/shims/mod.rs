//! Minimal local stand-ins for the not-yet-ported modules the four screens
//! import.
//!
//! Each module covers exactly what the ported files (and their carried-over
//! tests) reach, extracted from the Zig original. Reductions are marked
//! `PORT-STUB:`.

pub mod atlas;
pub mod button;
pub mod font;
pub mod gui;
pub mod mesh_builder;
pub mod sdl3;
pub mod shader;
pub mod text_field;
pub mod textures;
pub mod world;
