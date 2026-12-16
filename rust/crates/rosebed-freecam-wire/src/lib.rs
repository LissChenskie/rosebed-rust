//! Rust port of two small game modules from rosebed:
//!
//! - `src/game/Freecam.zig` - the detached spectator camera.
//! - `src/game/wire.zig` - conversions between world item stacks and the
//!   network packet representation, plus the sign-update packet builder.
//!
//! Both files import large subsystems that are being ported in parallel, so
//! this crate only depends on `rosebed-core` and carries minimal local shims
//! for the rest. Every shim is marked `PORT-STUB:` and mirrors exactly the
//! pieces the ported files use, with the real Zig module named next to it.

pub mod freecam;
pub mod wire;
