//! PORT-STUB: local stand-ins for the world modules `block_update.zig`
//! imports. Each submodule extracts only the surface the port uses from the
//! real Zig source; see the module docs for what was left out.

pub mod block;
pub mod chunk;
pub mod item;
pub mod light;
pub mod portal;
pub mod rail;
pub mod testing;
pub mod world;
