//! PORT-STUB: stands in for `src/world/World.zig`.
//!
//! The real port lives in `rosebed-world`, but it cannot be used here:
//! `rosebed-world` depends on `rosebed-save`, which depends on `rosebed-tiles`,
//! so a dependency back would be a cycle
//! (`rosebed-tiles -> rosebed-world -> rosebed-save -> rosebed-tiles`).
//!
//! Only the surface the tile modules (and the tests carried over from
//! `jukebox.zig` and `note.zig`) use is extracted from the real file: block
//! and metadata access, the jukebox/note tile maps, the aux-SFX and note
//! sinks, the dropped-item queue and `spillOrphanJukeboxes`.
//!
//! Chunk storage is reduced to a set of existing chunks plus a flat stone
//! floor, which is all `testing.flatWorld` needs; all fallible operations are
//! infallible here because nothing in this shim can run out of memory through
//! an error union. `AuxSfx` and the sink structs live at module level rather
//! than nested in `World`, since Rust structs have no nested declarations.

#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};

use rosebed_core::world::block_pos::BlockPos;

use crate::jukebox::Jukebox;
use crate::note::{Instrument, Note};

use super::block::{Block, Id, Stack};

pub const chunk_width: i32 = 16;
pub const chunk_height: i32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum AuxSfx {
    DispenserDispense = 1000,
    DispenserFail = 1001,
    DispenserLaunch = 1002,
    DoorToggle = 1003,
    Fizz = 1004,
    RecordPlay = 1005,
    DispenserSmoke = 2000,
    BlockBreak = 2001,
}

impl AuxSfx {
    pub fn from_id(id: i32) -> Option<AuxSfx> {
        match id {
            1000 => Some(AuxSfx::DispenserDispense),
            1001 => Some(AuxSfx::DispenserFail),
            1002 => Some(AuxSfx::DispenserLaunch),
            1003 => Some(AuxSfx::DoorToggle),
            1004 => Some(AuxSfx::Fizz),
            1005 => Some(AuxSfx::RecordPlay),
            2000 => Some(AuxSfx::DispenserSmoke),
            2001 => Some(AuxSfx::BlockBreak),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AuxSfxSink {
    pub context: *mut (),
    pub play: fn(*mut (), AuxSfx, BlockPos, i32),
}

#[derive(Clone, Copy)]
pub struct NoteSink {
    pub context: *mut (),
    pub play_note: fn(*mut (), BlockPos, Instrument, u8),
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

pub struct World {
    chunks: HashSet<(i32, i32)>,
    pub(crate) floor_height: u32,
    blocks: HashMap<BlockPos, Block>,
    metadata: HashMap<BlockPos, u8>,
    jukeboxes: HashMap<BlockPos, Jukebox>,
    notes: HashMap<BlockPos, Note>,
    pub dropped: Vec<DroppedBlock>,
    pub note_sink: Option<NoteSink>,
    pub aux_sfx_sink: Option<AuxSfxSink>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            chunks: HashSet::new(),
            floor_height: 0,
            blocks: HashMap::new(),
            metadata: HashMap::new(),
            jukeboxes: HashMap::new(),
            notes: HashMap::new(),
            dropped: Vec::new(),
            note_sink: None,
            aux_sfx_sink: None,
        }
    }

    pub fn create_chunk(&mut self, x: i32, z: i32) {
        self.chunks.insert((x, z));
    }

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn chunk_exists(&self, x: i32, z: i32) -> bool {
        self.chunks.contains(&(
            Self::floor_div(x, chunk_width),
            Self::floor_div(z, chunk_width),
        ))
    }

    fn in_bounds(pos: BlockPos) -> bool {
        pos.y >= 0 && pos.y < chunk_height
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if !Self::in_bounds(pos) {
            return Block::air;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return Block::air;
        }
        if let Some(block) = self.blocks.get(&pos) {
            return *block;
        }
        if pos.y < self.floor_height as i32 {
            Block::stone
        } else {
            Block::air
        }
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if !Self::in_bounds(pos) {
            return;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return;
        }
        self.blocks.insert(pos, id);
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if !Self::in_bounds(pos) {
            return 0;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return 0;
        }
        self.metadata.get(&pos).copied().unwrap_or(0)
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if !Self::in_bounds(pos) {
            return;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return;
        }
        self.metadata.insert(pos, value);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if !Self::in_bounds(pos) {
            return;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return;
        }
        self.blocks.insert(pos, id);
        self.metadata.insert(pos, meta);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if !Self::in_bounds(pos) {
            return;
        }
        if !self.chunk_exists(pos.x, pos.z) {
            return;
        }
        self.set_block_metadata(pos, meta);
    }

    pub fn jukebox_at(&mut self, pos: BlockPos) -> Option<&mut Jukebox> {
        self.jukeboxes.get_mut(&pos)
    }

    pub fn add_jukebox(&mut self, pos: BlockPos) -> &mut Jukebox {
        self.jukeboxes.entry(pos).or_default()
    }

    pub fn note_at(&mut self, pos: BlockPos) -> Option<&mut Note> {
        self.notes.get_mut(&pos)
    }

    pub fn add_note(&mut self, pos: BlockPos) -> &mut Note {
        self.notes.entry(pos).or_default()
    }

    pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
        let Some(sink) = self.aux_sfx_sink else {
            return;
        };
        (sink.play)(sink.context, effect, pos, data);
    }

    pub fn play_note_at(&mut self, pos: BlockPos, instrument: Instrument, pitch: u8) {
        // The Zig original first plays the instrument sound through the sound
        // sink; this shim has no sound sink, which no carried-over test needs.
        let Some(sink) = self.note_sink else {
            return;
        };
        (sink.play_note)(sink.context, pos, instrument, pitch);
    }

    pub fn spill_orphan_jukeboxes(&mut self) {
        let keys: Vec<BlockPos> = self.jukeboxes.keys().copied().collect();
        for pos in keys {
            if !self.chunk_exists(pos.x, pos.z) {
                continue;
            }
            if self.get_block(pos) == Block::jukebox {
                continue;
            }

            if let Some(record) = self.jukeboxes.get(&pos).and_then(|state| state.record) {
                self.dropped.push(DroppedBlock {
                    pos,
                    stack: Stack::new(Id::Item(record), 1),
                });
            }
            self.jukeboxes.remove(&pos);
        }
    }
}
