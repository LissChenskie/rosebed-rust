// World container and block-behavior dispatch from `src/world/World.zig`,
// covering exactly the surface `bed.zig` and `tnt.zig` need. Chunk storage is
// the real `rosebed-chunk` port; the container itself cannot be `rosebed-world`'s
// `World` because that crate wires its own no-op `tnt`/`redstone` behavior shims
// (see `rosebed_world::behavior_shims`) and does not depend on this crate, so
// adopting it would silently drop the TNT hooks this crate exists for. Lighting,
// persistence, entities, tile entities, scheduled ticks and the single-entry
// chunk cache are omitted; the full port lives in its own crate.

use std::collections::HashMap;

use rosebed_chunk::chunk::Chunk;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets::Sound;
use crate::shims::block::Block;
use crate::shims::redstone;
use crate::tnt;

/// `Chunk.width` from `src/world/Chunk.zig`, as the signed value the
/// chunk-coordinate math uses.
pub const WIDTH: i32 = rosebed_chunk::chunk::WIDTH as i32;
/// `Chunk.height`.
pub const HEIGHT: i32 = rosebed_chunk::chunk::HEIGHT as i32;
/// `Chunk.volume`.
pub const VOLUME: usize = rosebed_chunk::chunk::VOLUME;

/// `World.ChunkCoord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

/// `World.PrimedTnt`. Kept local rather than re-exported from `rosebed-world`
/// so this shim's surface stays minimal: only this tiny type is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

/// The `playSound` half of `World.SoundSink`; `playRecord` is not used by the
/// ported files and is omitted, so this is a minimal local subset of
/// `rosebed-world`'s full sink.
#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
}

/// PORT-STUB: subset of `World`. Chunk storage is the real `rosebed-chunk`
/// port and `allocator` is dropped (Rust collections own their storage). The
/// container is not `rosebed-world::World`: that crate routes block changes
/// through its own `behavior_shims`, where `tnt` and `redstone` are no-ops,
/// and it does not depend on this crate - adopting it would silently drop the
/// TNT hooks this crate exists for. `rosebed-redstone`'s `world::World` wrapper
/// (used here for its query functions) routes redstone back into that crate,
/// but its TNT hook is the same no-op shim and it has no seat for this crate's
/// hooks either. The last-chunk cache is omitted (a lookup accelerator with no
/// observable effect).
pub struct World {
    pub chunks: HashMap<ChunkCoord, Box<Chunk>>,
    pub changed: Vec<BlockPos>,
    pub primed: Vec<PrimedTnt>,
    pub rand: JavaRandom,
    pub editing_blocks: bool,
    pub sound_sink: Option<SoundSink>,
}

impl World {
    /// `World.init` with the allocator dropped.
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            changed: Vec::new(),
            primed: Vec::new(),
            rand: JavaRandom::new(0),
            editing_blocks: false,
            sound_sink: None,
        }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks
            .get(&ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .map(|chunk| &**chunk)
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry(ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .or_insert_with(|| Box::new(Chunk::init(chunk_x, chunk_z)))
    }

    fn chunk_coord(pos: BlockPos) -> ChunkCoord {
        ChunkCoord {
            x: pos.x.div_euclid(WIDTH),
            z: pos.z.div_euclid(WIDTH),
        }
    }

    fn local(pos: BlockPos) -> (u32, u32, u32) {
        (
            pos.x.rem_euclid(WIDTH) as u32,
            pos.y as u32,
            pos.z.rem_euclid(WIDTH) as u32,
        )
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(WIDTH), pos.z.div_euclid(WIDTH)) else {
            return Block::air;
        };
        let (x, y, z) = Self::local(pos);
        chunk.get_block(x, y, z)
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self.chunks.get_mut(&Self::chunk_coord(pos)) else {
            return;
        };
        let (x, y, z) = Self::local(pos);
        chunk.set_block(x, y, z, id);
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(WIDTH), pos.z.div_euclid(WIDTH)) else {
            return 0;
        };
        let (x, y, z) = Self::local(pos);
        chunk.get_block_metadata(x, y, z)
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self.chunks.get_mut(&Self::chunk_coord(pos)) else {
            return;
        };
        let (x, y, z) = Self::local(pos);
        chunk.set_block_metadata(x, y, z, value);
    }

    pub fn play_sound_effect(&self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        let Some(sink) = self.sound_sink else {
            return;
        };
        (sink.play_sound)(sink.context, sound, at, volume, pitch);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }

        let (x, y, z) = Self::local(pos);
        let (previous, previous_meta) = {
            let Some(chunk) = self.chunks.get_mut(&Self::chunk_coord(pos)) else {
                return;
            };
            let previous = chunk.get_block(x, y, z);
            let previous_meta = chunk.get_block_metadata(x, y, z);
            chunk.set_block(x, y, z, id);
            // PORT-STUB: `redstone.onBlockRemoved` is forwarded to the local
            // shim, whose update half is a no-op because `rosebed-redstone`
            // is typed to its own `redstone::world::World` wrapper;
            // `leaf_decay.onBlockRemoved` is not present because
            // `rosebed-leaf-decay` drives its own world double. The metadata
            // is therefore written together with the id.
            chunk.set_block_metadata(x, y, z, meta);
            (previous, previous_meta)
        };

        if previous != id {
            redstone::on_block_removed(self, pos, previous, previous_meta);
        }
        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        self.changed.push(pos);
        let source = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, source);
    }

    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        if self.editing_blocks {
            return;
        }
        for (dx, dy, dz) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            self.on_neighbor_block_change(pos.offset(dx, dy, dz), source);
        }
    }

    /// PORT-STUB: only the `tnt` hook is live. `redstone` is forwarded to the
    /// local shim, whose update half is a no-op (its `World` wrapper cannot be
    /// fed this container); the `portal`, `block_update`, `rail` and
    /// `leaf_decay` hooks are absent because their real ports drive their own
    /// World types, and `fluid` is trait-based (`FluidWorld`) but the ported
    /// bed/TNT files never need it, so it is not wired.
    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        if id == Block::tnt {
            tnt::on_block_added(self, pos);
        }
        redstone::on_block_added(self, pos, id);
    }

    /// PORT-STUB: only the `tnt` hook is live (see `on_block_added`).
    fn on_neighbor_block_change(&mut self, pos: BlockPos, source: Block) {
        let id = self.get_block(pos);
        if id == Block::tnt {
            tnt::on_neighbor_change(self, pos, source);
        }
        redstone::on_neighbor_change(self, pos, source);
    }
}
