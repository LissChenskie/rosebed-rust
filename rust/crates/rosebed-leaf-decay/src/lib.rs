//! Rust port of rosebed's leaf decay: `src/world/leaf_decay.zig`.
//!
//! The block registry and the chunk column come from the real `rosebed-block`
//! and `rosebed-chunk` ports. The world seam still lives under [`shims`] as a
//! local test double: `rosebed-world` ports the whole `World` (random ticks,
//! weather, frost and the notification chain included), but its own
//! `leaf_decay` hook is still a pair of no-op shims, and this crate cannot be
//! wired into it from here - the dependency edge has to point world ->
//! leaf-decay, mirroring `World.zig` importing `leaf_decay.zig`. Every reduced
//! spot is marked `PORT-STUB (kept):`.

pub mod leaf_decay;
pub mod shims;
