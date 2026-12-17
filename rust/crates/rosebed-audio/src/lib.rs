//! Rust port of rosebed's audio manager.
//!
//! [`manager`] ports `src/audio/Manager.zig`: the SDL mixer front end, the
//! fixed voice bank and the sound/music resource pools.
//!
//! [`sdl_mixer`] is the real SDL3_mixer backend for the mixer traits, compiled
//! by the `sdl-mixer` feature.

pub mod manager;

#[cfg(feature = "sdl-mixer")]
pub mod sdl_mixer;
