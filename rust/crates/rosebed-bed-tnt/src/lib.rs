//! Rust port of two small rosebed modules:
//!
//! - `src/game/bed.zig` - blowing up a bed.
//! - `src/world/tnt.zig` - TNT ignition and fusing.
//!
//! Both files import large subsystems that are being ported in parallel, so
//! this crate depends on `rosebed-core`, `rosebed-block`, `rosebed-chunk`, the
//! generated `rosebed-assets` registry and `rosebed-redstone` (for the query
//! helpers that are generic over its `WorldView`), and carries local shims for
//! the rest. Shims still standing in for unported modules are marked
//! `PORT-STUB:` and mirror exactly the pieces the ported files use, with the
//! real Zig module named next to them.

pub mod bed;
pub mod shims;
pub mod tnt;
