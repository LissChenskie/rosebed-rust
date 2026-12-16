//! Rust port of rosebed's leaf decay: `src/world/leaf_decay.zig`.
//!
//! `leaf_decay` imports pieces of the world that are not ported yet (the
//! block registry, `World` and `Chunk`). Those live under [`shims`] as minimal
//! local stand-ins extracted from the Zig originals; every reduced spot is
//! marked `PORT-STUB:`.

pub mod leaf_decay;
pub mod shims;
