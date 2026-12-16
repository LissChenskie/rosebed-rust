//! Rust port of rosebed's chat command parser.
//!
//! The port lives in [`commands`] (from `src/game/commands.zig`). The modules
//! `commands.zig` imports but that are not ported yet are shimmed inside it
//! and marked `PORT-STUB`.

pub mod commands;
