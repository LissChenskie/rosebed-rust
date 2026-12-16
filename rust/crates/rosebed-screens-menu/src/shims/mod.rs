//! PORT-STUB dependency shims.
//!
//! These modules stand in for the render and game modules the menu screens
//! import that are not available as ported crates yet. Each one keeps only
//! what the four ported screens use, with signatures taken from the real Zig
//! sources.

pub mod atlas;
pub mod button;
pub mod font;
pub mod game;
pub mod gl;
pub mod gui;
pub mod mesh_builder;
pub mod text_wrap;
pub mod world;
