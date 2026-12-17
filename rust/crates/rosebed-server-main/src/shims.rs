//! PORT-STUB: the last adapters for `src/server/main.zig`.
//!
//! Everything that has a matching real API now comes from the ported crates:
//! `rosebed-save` for `save`, `rosebed-world` for `Difficulty`, `AuxSfx`,
//! `ChunkCoord` and `Access`, `rosebed-light` for the brightness table,
//! `rosebed-chunk` for the chunk payload, `rosebed-entities` for
//! `Blast`/`Struck`/`Collected` and `rosebed-terrain` for the dimension
//! helpers. Only [`WorldSaveExt`] remains.

use rosebed_server::shims::world;

// ---------------------------------------------------------------------------
// world.World save hooks (src/world/World.zig)
// ---------------------------------------------------------------------------

/// PORT-STUB: the session drives `rosebed-server`'s [`world::World`] shim,
/// which stores chunks but has no persistence at all (`persistence`,
/// `save_queue` and the tile-entity stores live on
/// `rosebed_world::world::World`). That real World is a different type the
/// session never operates on, and its `Persistence` hook holds a
/// `*mut rosebed_world::save_adapter::Save`, not the `rosebed_save::save::Save`
/// the server owns. The signatures match the real methods, so the adapter can
/// be dropped mechanically once the session world is the real one; on a world
/// without persistence they are no-ops exactly like the real ones.
pub trait WorldSaveExt {
    fn save_dirty_maps(&mut self) -> std::io::Result<()>;
    fn begin_save_round(&mut self);
    fn save_queued_chunks(&mut self, limit: usize) -> std::io::Result<usize>;
}

impl WorldSaveExt for world::World {
    fn save_dirty_maps(&mut self) -> std::io::Result<()> {
        // The server World shim has no persistence.
        Ok(())
    }

    fn begin_save_round(&mut self) {
        // The server World shim has no save queue.
    }

    fn save_queued_chunks(&mut self, _limit: usize) -> std::io::Result<usize> {
        // The server World shim has no save queue.
        Ok(0)
    }
}
