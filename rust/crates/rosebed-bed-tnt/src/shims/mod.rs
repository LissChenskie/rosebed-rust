//! Local shims for the modules `bed.zig` and `tnt.zig` import that are still
//! being ported in parallel. Each file names the real Zig module it replaces
//! and mirrors only the surface the two ported files use. `assets` is not a
//! stub: it re-exports the generated `rosebed-assets` registry.

pub mod assets;
pub mod block;
pub mod explosion;
pub mod level;
pub mod redstone;
pub mod testing;
pub mod world;
