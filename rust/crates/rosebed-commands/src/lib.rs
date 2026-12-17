//! Rust port of rosebed's chat command parser.
//!
//! The port lives in [`commands`] (from `src/game/commands.zig`). The modules
//! `commands.zig` imports are the real workspace ports: `world` pieces come
//! from `rosebed-core`, `rosebed-block`, `rosebed-item` and `rosebed-world`,
//! and achievements from `rosebed-achievements`.

pub mod commands;
