//! PORT-STUB: the last adapters for `src/server/main.zig`.
//!
//! Everything that has a matching real API now comes from the ported crates:
//! `rosebed-save` for `save`, `rosebed-world` for `Difficulty`, `AuxSfx` and
//! `Access`, `rosebed-light` for the brightness table, `rosebed-chunk` for the
//! chunk payload, `rosebed-entities` for `Blast`/`Struck`/`Collected` and
//! `rosebed-terrain` for the dimension helpers. Only [`WorldSaveExt`] remains.

use rosebed_server::shims::world;

// ---------------------------------------------------------------------------
// world.World save hooks (src/world/World.zig)
// ---------------------------------------------------------------------------

/// PORT-STUB: the session drives `rosebed-server`'s [`world::World`] shim,
/// which stores chunks but has no persistence at all. The real
/// `rosebed_world::world::World` does have `save_dirty_maps`, `begin_save_round`
/// and `save_queued_chunks`, but it is a different type that the session never
/// operates on, so these hooks stay no-ops here. The signatures mirror the Zig
/// originals (`saveQueuedChunks` returns the number of queued chunks left).
pub trait WorldSaveExt {
    fn save_dirty_maps(&mut self) -> std::io::Result<()>;
    fn begin_save_round(&mut self) -> std::io::Result<()>;
    fn save_queued_chunks(&mut self, limit: usize) -> std::io::Result<usize>;
}

impl WorldSaveExt for world::World {
    fn save_dirty_maps(&mut self) -> std::io::Result<()> {
        // The server World shim has no persistence.
        Ok(())
    }

    fn begin_save_round(&mut self) -> std::io::Result<()> {
        // The server World shim has no persistence.
        Ok(())
    }

    fn save_queued_chunks(&mut self, _limit: usize) -> std::io::Result<usize> {
        // The server World shim has no persistence.
        Ok(0)
    }
}
