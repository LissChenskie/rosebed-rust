//! Local stand-ins for the unported `game` and `world` layers.
//!
//! Each item here is extracted from the real Zig sources and only covers what
//! `Session.zig` touches. Items that could not be ported faithfully carry a
//! `PORT-STUB:` marker.

pub mod game;
pub mod world;
