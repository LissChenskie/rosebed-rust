//! Rust port of two small game modules from rosebed:
//!
//! - `src/game/Freecam.zig` - the detached spectator camera.
//! - `src/game/wire.zig` - conversions between world item stacks and the
//!   network packet representation, plus the sign-update packet builder.
//!
//! The subsystems these files import are now provided by their real ports:
//! `rosebed-block` for the world's `Id`/`Stack`, `rosebed-tiles` for the sign
//! tile entity, `rosebed-net` for the packet types and `rosebed-player` for
//! the mouse-turn curve. `rosebed-core` supplies `BlockPos`, `Vec3` and
//! `Mat4`.

pub mod freecam;
pub mod wire;
