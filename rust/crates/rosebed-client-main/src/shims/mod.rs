//! Local stand-ins for the unported `app.zig` and `sdl3` dependencies.
//!
//! Each item here is extracted from the real sources and only covers what
//! `src/client/main.zig` touches. Items that could not be ported faithfully
//! carry a `PORT-STUB:` marker.

pub mod app;
pub mod sdl3;
