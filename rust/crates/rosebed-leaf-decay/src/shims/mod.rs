//! Local stand-ins for the world seam that `leaf_decay.zig` imports.
//!
//! The block registry and the chunk column are the real ports
//! (`rosebed-block`, `rosebed-chunk`), so the only remaining stand-in is the
//! [`world`] test double. `rosebed-world` ports the whole `World`, but its
//! `leaf_decay` hook is still a no-op shim, and this crate cannot be wired into
//! it from here (the dependency has to point world -> leaf-decay, mirroring
//! `World.zig` importing `leaf_decay.zig`). Reduced spots are marked
//! `PORT-STUB (kept):`.

pub mod world;
