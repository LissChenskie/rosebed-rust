//! Local shims for the modules `bed.zig` and `tnt.zig` import that are still
//! being ported in parallel. Each file names the real Zig module it replaces
//! and mirrors only the surface the two ported files use. `block` is an adapter
//! over the real `rosebed-block` port, `world` uses the real `rosebed-chunk`
//! storage, and `assets` re-exports the generated `rosebed-assets` registry;
//! the rest are kept shims.

pub mod assets;
pub mod block;
pub mod explosion;
pub mod level;
pub mod redstone;
pub mod testing;
pub mod world;
