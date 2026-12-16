// PORT-STUB: local stand-ins for the not-yet-ported `world` subsystems.
//!
//! Each module extracts only the pieces `physics.zig` and `raycast.zig` use
//! from the corresponding Zig source, keeping the original behavior for those
//! pieces.

pub mod block;
pub mod fluid;
pub mod piston;
pub mod world;
