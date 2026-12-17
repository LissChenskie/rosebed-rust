//! PORT-STUB: stands in for `src/world/World.zig`.
//!
//! The real port lives in `rosebed-world`, but it cannot be used here:
//! `rosebed-world` depends on `rosebed-save`, which depends on `rosebed-tiles`,
//! so a dependency back would be a cycle
//! (`rosebed-tiles -> rosebed-world -> rosebed-save -> rosebed-tiles`).
//!
//! Only the surface the tile modules (and the tests carried over from
//! `jukebox.zig` and `note.zig`) use is extracted from the real file: block
//! and metadata access, the jukebox/note tile maps, the aux-SFX, note and
//! sound sinks, the dropped-item queue and `spillOrphanJukeboxes`.
//!
//! Chunk storage is reduced to a set of existing chunks plus block/metadata
//! maps, which is all `testing.flatWorld` needs; all fallible operations are
//! infallible here because nothing in this shim can run out of memory through
//! an error union. Block-change notifications are reduced to the raw writes:
//! the redstone, leaf-decay, fluid, TNT and neighbour-update logic all lives
//! in `rosebed-world`, which cannot be a dependency of this crate (see the
//! cycle note above). `AuxSfx` and the sink structs live at module level
//! rather than nested in `World`, since Rust structs have no nested
//! declarations.

#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};

use rosebed_assets::Sound;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use crate::jukebox::Jukebox;
use crate::note::{self, Instrument, Note};

use super::block::{Block, Id, Stack};

pub const chunk_width: i32 = 16;
pub const chunk_height: i32 = 128;
pub const note_volume: f32 = 3.0;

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

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
    pub play_record: fn(*mut (), Option<&[u8]>, BlockPos),
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

pub struct World {
    chunks: HashSet<(i32, i32)>,
    blocks: HashMap<BlockPos, Block>,
    metadata: HashMap<BlockPos, u8>,
    jukeboxes: HashMap<BlockPos, Jukebox>,
    notes: HashMap<BlockPos, Note>,
    pub dropped: Vec<DroppedBlock>,
    pub sound_sink: Option<SoundSink>,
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
            blocks: HashMap::new(),
            metadata: HashMap::new(),
            jukeboxes: HashMap::new(),
            notes: HashMap::new(),
            dropped: Vec::new(),
            sound_sink: None,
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
        self.blocks.get(&pos).copied().unwrap_or(Block::air)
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

    pub fn play_sound_effect(&self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        let Some(sink) = self.sound_sink else {
            return;
        };
        (sink.play_sound)(sink.context, sound, at, volume, pitch);
    }

    pub fn play_record(&self, name: Option<&[u8]>, pos: BlockPos) {
        let Some(sink) = self.sound_sink else {
            return;
        };
        (sink.play_record)(sink.context, name, pos);
    }

    pub fn play_note_at(&mut self, pos: BlockPos, instrument: Instrument, pitch: u8) {
        self.play_sound_effect(
            pos.center(),
            instrument.sound_name(),
            note_volume,
            note::pitch_of(pitch),
        );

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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct SoundLog {
        sound: Option<Sound>,
        at: Option<Vec3>,
        volume: f32,
        pitch: f32,
        record: Option<String>,
        notes: usize,
    }

    impl SoundLog {
        fn record_sound(context: *mut (), sound: Sound, at: Vec3, volume: f32, pitch: f32) {
            let log: &mut SoundLog = unsafe { &mut *(context as *mut SoundLog) };
            log.sound = Some(sound);
            log.at = Some(at);
            log.volume = volume;
            log.pitch = pitch;
        }

        fn record_record(context: *mut (), name: Option<&[u8]>, _: BlockPos) {
            let log: &mut SoundLog = unsafe { &mut *(context as *mut SoundLog) };
            log.record = name.map(|name| String::from_utf8_lossy(name).into_owned());
        }

        fn record_note(context: *mut (), _: BlockPos, _: Instrument, _: u8) {
            let log: &mut SoundLog = unsafe { &mut *(context as *mut SoundLog) };
            log.notes += 1;
        }

        fn sound_sink(&mut self) -> SoundSink {
            SoundSink {
                context: self as *mut SoundLog as *mut (),
                play_sound: SoundLog::record_sound,
                play_record: SoundLog::record_record,
            }
        }

        fn note_sink(&mut self) -> NoteSink {
            NoteSink {
                context: self as *mut SoundLog as *mut (),
                play_note: SoundLog::record_note,
            }
        }
    }

    #[test]
    fn a_note_plays_its_instrument_sound_before_reaching_the_note_sink() {
        let mut w = World::new();
        let mut log = SoundLog::default();
        w.sound_sink = Some(log.sound_sink());
        w.note_sink = Some(log.note_sink());

        w.play_note_at(BlockPos::new(4, 5, 6), Instrument::Bass, 9);

        assert_eq!(Some(Instrument::Bass.sound_name()), log.sound);
        assert_eq!(Some(BlockPos::new(4, 5, 6).center()), log.at);
        assert_eq!(note_volume, log.volume);
        assert_eq!(note::pitch_of(9), log.pitch);
        assert_eq!(1, log.notes);
    }

    #[test]
    fn the_sound_still_plays_without_a_note_sink() {
        let mut w = World::new();
        let mut log = SoundLog::default();
        w.sound_sink = Some(log.sound_sink());

        w.play_note_at(BlockPos::new(0, 0, 0), Instrument::Harp, 0);

        assert_eq!(Some(Instrument::Harp.sound_name()), log.sound);
        assert_eq!(0, log.notes);
    }

    #[test]
    fn a_record_request_reaches_the_sound_sink_untouched() {
        let mut w = World::new();
        let mut log = SoundLog::default();
        w.sound_sink = Some(log.sound_sink());

        w.play_record(Some(b"cat"), BlockPos::new(1, 2, 3));

        assert_eq!(Some("cat".to_owned()), log.record);
    }
}
