//! Rust port of two small rosebed modules:
//!
//! - `src/game/bed.zig` - blowing up a bed.
//! - `src/world/tnt.zig` - TNT ignition and fusing.
//!
//! Both files import large subsystems that are being ported in parallel, so
//! this crate depends only on `rosebed-core` and carries minimal local shims
//! for the rest. Every shim is marked `PORT-STUB:` and mirrors exactly the
//! pieces the ported files use, with the real Zig module named next to it.

pub mod bed;
pub mod shims;
pub mod tnt;
