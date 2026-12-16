//! PORT-STUB: adapters for the modules `src/remote/Connection.zig` imports
//! that the real ported crates do not serve yet.
//!
//! `assets`, `world` and `game` each live in their own file; every remaining
//! stand-in inside them is marked `PORT-STUB:` with the exact reason it is kept.

pub mod assets;
pub mod game;
pub mod world;
