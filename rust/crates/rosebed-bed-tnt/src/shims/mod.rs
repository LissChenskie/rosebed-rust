//! PORT-STUB: local stand-ins for the modules `bed.zig` and `tnt.zig` import
//! that are still being ported in parallel. Each file names the real Zig
//! module it replaces and mirrors only the surface the two ported files use.

pub mod assets;
pub mod block;
pub mod explosion;
pub mod level;
pub mod redstone;
pub mod testing;
pub mod world;
