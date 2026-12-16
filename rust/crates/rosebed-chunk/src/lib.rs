//! Rust port of rosebed's chunk storage: the 16x128x16 chunk column, the
//! nibble arrays backing its metadata and lighting, and the two serialized
//! formats (the raw payload and the NBT `Level` compound).
//!
//! Each module mirrors its Zig original operation for operation. `block_shim`
//! stands in for `src/world/block.zig` until that module is ported; the rest
//! are direct ports.

pub mod block_shim;
pub mod chunk;
pub mod nibble_array;
pub mod chunk_payload;
pub mod chunk_nbt;
