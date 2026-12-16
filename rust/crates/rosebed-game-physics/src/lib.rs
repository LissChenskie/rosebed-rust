//! Rust port of rosebed's `src/game/physics.zig` and `src/game/raycast.zig`.

pub mod physics;
pub mod raycast;

/// PORT-STUB: local stand-ins for the not-yet-ported `world` subsystems
/// (`block.zig`, `World.zig`, `Chunk.zig`, `fluid.zig`, `piston.zig`).
pub mod shim;
