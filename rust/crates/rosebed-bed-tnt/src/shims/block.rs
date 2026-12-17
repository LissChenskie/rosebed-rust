//! Adapter over the real `rosebed-block` port of `src/world/block.zig`.
//!
//! `Block`, `Side`, the id constants and the metadata helpers (`bedFacing`,
//! `bedStep`, `isPowered`, `repeaterFacing`, ...) all come from the workspace
//! port, so this module is a plain re-export kept under the name the ported
//! files use.

pub use rosebed_block::block::*;
