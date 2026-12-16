// PORT-STUB: Minimal extraction of `src/world/World.zig` covering exactly the
// block storage, metadata access, change notification and sound dispatch that
// `bed.zig` and `tnt.zig` need. Lighting, persistence, entities, tile
// entities, scheduled ticks and the single-entry chunk cache are omitted; the
// full port lives in its own crate.

use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets::Sound;
use crate::shims::block::Block;
use crate::shims::redstone;
use crate::tnt;

/// `Chunk.width` from `src/world/Chunk.zig`.
pub const WIDTH: i32 = 16;
/// `Chunk.height` from `src/world/Chunk.zig`.
pub const HEIGHT: i32 = 128;
/// `Chunk.volume`.
pub const VOLUME: usize = (WIDTH * HEIGHT * WIDTH) as usize;

/// `World.ChunkCoord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

/// The block/metadata storage of `Chunk.zig`. The nibble arrays are stored as
/// one byte per cell here; values are masked to four bits on the way out.
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Box<[Block]>,
    pub metadata: Box<[u8]>,
}

impl Chunk {
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::air; VOLUME].into_boxed_slice(),
            metadata: vec![0; VOLUME].into_boxed_slice(),
        }
    }

    /// `Chunk.blockIndex`: `(x << 11) | (z << 7) | y`.
    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata[Self::block_index(x, y, z)] & 0xf
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata[Self::block_index(x, y, z)] = value & 0xf;
    }
}

/// `World.PrimedTnt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

/// The `playSound` half of `World.SoundSink`; `playRecord` is not used by the
/// ported files and is omitted.
#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
}

/// PORT-STUB: subset of `World`. `allocator` is dropped (Rust collections own
/// their storage) and the last-chunk cache is omitted (a lookup accelerator
/// with no observable effect).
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
            // PORT-STUB: `redstone.onBlockRemoved` and
            // `leaf_decay.onBlockRemoved` are no-ops here, so the metadata is
            // written together with the id instead of between them.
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

    /// PORT-STUB: only the `tnt` hook is live; the other block-behavior hooks
    /// (`portal`, `fluid`, `block_update`, `rail`, `redstone`) are no-ops here.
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
