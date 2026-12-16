//! Rust port of rosebed's platform runtime pieces.
//!
//! This crate covers two std-only Zig files: `src/core/process.zig` (memory
//! usage sampling per operating system) and `src/audio/Pool.zig` (the grouped
//! audio source pool).

pub mod process;
pub mod audio_pool;
