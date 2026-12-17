//! Rust port of rosebed's leaf decay: `src/world/leaf_decay.zig`.
//!
//! The block registry and the chunk column come from the real `rosebed-block`
//! and `rosebed-chunk` ports. The world seam still lives under [`shims`] as a
//! local test double: `rosebed-world` is ported, but its own `leaf_decay` hook
//! is a no-op shim, and wiring this crate into it would mean changing
//! `rosebed-world` (the dependency points world -> leaf-decay, mirroring
//! `World.zig` importing `leaf_decay.zig`). Every reduced spot is marked
//! `PORT-STUB:`.

pub mod leaf_decay;
pub mod shims;
