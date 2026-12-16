//! Local stand-ins for the dependencies of the ported screens that are not
//! ported yet.
//!
//! Signatures are extracted from the real Zig sources; behaviour is modelled
//! only as far as the four screen modules need it. Every stub is marked with
//! `PORT-STUB:` in the place it stands in for the real thing.

// A shim is a subset by nature: pieces kept for signature fidelity may not be
// reachable until the screens or the real modules grow into them.
#![allow(dead_code)]

pub mod atlas;
pub mod button;
pub mod font;
pub mod game;
pub mod gui;
pub mod scroll_list;
pub mod sdl3;
pub mod texture_pack;
pub mod world;
