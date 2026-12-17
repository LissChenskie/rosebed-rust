//! Adapter onto the real workspace world crates.
//!
//! `World`, `Chunk`, `Block`, item stacks, tile entities, the generator and the
//! TNT fuse are re-exported from their real ports (`rosebed-world`,
//! `rosebed-chunk`, `rosebed-block`, `rosebed-terrain` and `rosebed-bed-tnt`).
//! The two helpers below only bridge Zig's enum casts to the Rust enums.

pub use rosebed_bed_tnt::tnt;
pub use rosebed_block::block::Block;
pub use rosebed_chunk::chunk::{Chunk, HEIGHT as CHUNK_HEIGHT, WIDTH as CHUNK_WIDTH};
pub use rosebed_chunk::chunk_payload;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_item::item::Item;
pub use rosebed_terrain::generator::{Dimension, Generator};
pub use rosebed_world::stack_shim::{Id, Stack};
// PORT-STUB: `rosebed-tiles` is the real tile-entity port and `rosebed-world`
// re-uses it inside `rosebed_world::tile_shims` (its `sign` is re-exported in
// full and `note`'s state/NBT half comes straight from it), but `World` stores
// the `tile_shims` types: `chest`, `dispenser`, `furnace` and the `Items`
// codec still hold `stack_shim::Stack`, the public pair with the
// `numeric`/`from_numeric`/`block_meta` accessors workspace crates call.
// Dependency crates may not be modified here, so the connection uses the
// types `World` actually exposes.
pub use rosebed_world::tile_shims::{chest, note, sign};
pub use rosebed_world::world::{AuxSfx, AuxSfxSink, ChunkCoord, EntityIo, EntityProbe, World};

/// The `Dimension` helper `generator.zig` exposes.
pub trait DimensionExt {
    /// Zig `@fromBackingInt(@intCast(raw))`; the original traps on a value
    /// outside the enum in safe builds.
    fn from_backing_int(value: i32) -> Dimension;
}

impl DimensionExt for Dimension {
    fn from_backing_int(value: i32) -> Dimension {
        match value {
            0 => Dimension::Overworld,
            -1 => Dimension::Nether,
            other => panic!("invalid dimension {other}"),
        }
    }
}

/// Zig `@fromBackingInt(@intCast(instrument))` for the note-block packet. The
/// original traps on a value outside the enum in safe builds; the wire value is
/// untrusted, so an unknown instrument is dropped instead.
pub fn note_instrument_from_backing_int(value: u8) -> Option<note::Instrument> {
    Some(match value {
        0 => note::Instrument::Harp,
        1 => note::Instrument::BassDrum,
        2 => note::Instrument::Snare,
        3 => note::Instrument::Click,
        4 => note::Instrument::Bass,
        _ => return None,
    })
}
