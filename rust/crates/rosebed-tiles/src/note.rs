//! Port of `src/world/note.zig`: the note-block tile entity and its
//! interactions.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use rosebed_assets::{self as assets, Sound};
use crate::shims::block::{Block, Material};
use crate::shims::world::World;
use crate::tile;

pub const id_key: &[u8] = b"Music";
pub const pitch_count: u8 = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Instrument {
    Harp = 0,
    BassDrum = 1,
    Snare = 2,
    Click = 3,
    Bass = 4,
}

impl Instrument {
    pub fn sound_name(self) -> Sound {
        match self {
            Instrument::Harp => assets::sounds::note::harp,
            Instrument::BassDrum => assets::sounds::note::bd,
            Instrument::Snare => assets::sounds::note::snare,
            Instrument::Click => assets::sounds::note::hat,
            Instrument::Bass => assets::sounds::note::bassattack,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub note: u8,
    pub powered: bool,
}

pub fn instrument_under(world_map: &World, pos: BlockPos) -> Instrument {
    match world_map.get_block(pos.offset(0, -1, 0)).material() {
        Material::Rock => Instrument::BassDrum,
        Material::Sand => Instrument::Snare,
        Material::Glass => Instrument::Click,
        Material::Wood => Instrument::Bass,
        _ => Instrument::Harp,
    }
}

pub fn pitch_of(note: u8) -> f32 {
    let step = (note as f64 - 12.0) / 12.0;
    // std.math.pow(f64, 2.0, step) hits Zig's `x == 2` fast path: @exp2(step).
    step.exp2() as f32
}

pub fn change_pitch(world_map: &mut World, pos: BlockPos) {
    let state = world_map.add_note(pos);
    state.note = (state.note + 1) % pitch_count;
}

pub fn trigger(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos.offset(0, 1, 0)).material() != Material::Air {
        return;
    }
    let note = world_map.add_note(pos).note;
    world_map.play_note_at(pos, instrument_under(world_map, pos), note);
}

pub fn on_activated(world_map: &mut World, pos: BlockPos, id: Block) -> bool {
    if id != Block::note_block {
        return false;
    }
    change_pitch(world_map, pos);
    trigger(world_map, pos);
    true
}

pub fn on_punched(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::note_block {
        return;
    }
    trigger(world_map, pos);
}

pub fn on_power_change(world_map: &mut World, pos: BlockPos, powered: bool) {
    let state = world_map.add_note(pos);
    if state.powered == powered {
        return;
    }
    state.powered = powered;
    if powered {
        trigger(world_map, pos);
    }
}

pub fn store(pos: BlockPos, state: &Note) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);
    nbt::put_duped(&mut compound, b"note", Tag::Byte(state.note as i8));

    Tag::Compound(compound)
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Note,
}

pub fn is_note(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

fn byte_field(compound: &Compound, key: &[u8]) -> Option<i8> {
    match compound.get(key) {
        Some(Tag::Byte(value)) => Some(*value),
        _ => None,
    }
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_note(compound) {
        return None;
    }

    let raw = byte_field(compound, b"note").unwrap_or(0);
    let note: u8 = if raw < 0 {
        0
    } else {
        (raw as u8).min(pitch_count - 1)
    };

    Some(Placed {
        pos: tile::position(compound)?,
        state: Note { note, powered: false },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::Block;
    use crate::shims::testing;
    use crate::shims::world::NoteSink;

    #[test]
    fn the_block_under_the_note_block_picks_the_instrument() {
        let mut w = testing::flat_world(4);

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::stone);
        w.set_block_with_notify(BlockPos::new(8, 5, 8), Block::note_block);
        assert_eq!(
            Instrument::BassDrum,
            instrument_under(&w, BlockPos::new(8, 5, 8))
        );

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::sand);
        assert_eq!(Instrument::Snare, instrument_under(&w, BlockPos::new(8, 5, 8)));

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::glass);
        assert_eq!(Instrument::Click, instrument_under(&w, BlockPos::new(8, 5, 8)));

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::planks);
        assert_eq!(Instrument::Bass, instrument_under(&w, BlockPos::new(8, 5, 8)));

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::wool);
        assert_eq!(Instrument::Harp, instrument_under(&w, BlockPos::new(8, 5, 8)));
    }

    #[test]
    fn right_clicking_walks_the_note_up_and_wraps_after_two_octaves() {
        let mut w = testing::flat_world(4);
        w.set_block_with_notify(BlockPos::new(8, 5, 8), Block::note_block);

        assert!(w.note_at(BlockPos::new(8, 5, 8)).is_none());

        change_pitch(&mut w, BlockPos::new(8, 5, 8));
        assert_eq!(1, w.note_at(BlockPos::new(8, 5, 8)).unwrap().note);

        for _ in 0..pitch_count {
            change_pitch(&mut w, BlockPos::new(8, 5, 8));
        }
        assert_eq!(1, w.note_at(BlockPos::new(8, 5, 8)).unwrap().note);
    }

    #[test]
    fn a_note_block_with_something_on_its_head_stays_quiet() {
        let mut w = testing::flat_world(4);
        w.set_block_with_notify(BlockPos::new(8, 5, 8), Block::note_block);
        w.set_block_with_notify(BlockPos::new(8, 6, 8), Block::stone);

        let mut heard: usize = 0;
        w.note_sink = Some(NoteSink {
            context: &mut heard as *mut usize as *mut (),
            play_note: count_note,
        });

        trigger(&mut w, BlockPos::new(8, 5, 8));
        assert_eq!(0, heard);

        w.set_block_with_notify(BlockPos::new(8, 6, 8), Block::air);
        trigger(&mut w, BlockPos::new(8, 5, 8));
        assert_eq!(1, heard);
    }

    fn count_note(context: *mut (), _: BlockPos, _: Instrument, _: u8) {
        let heard: &mut usize = unsafe { &mut *(context as *mut usize) };
        *heard += 1;
    }

    #[test]
    fn a_note_block_only_sounds_on_the_rising_edge_of_redstone_power() {
        let mut w = testing::flat_world(4);
        w.set_block_with_notify(BlockPos::new(8, 5, 8), Block::note_block);

        let mut heard: usize = 0;
        w.note_sink = Some(NoteSink {
            context: &mut heard as *mut usize as *mut (),
            play_note: count_note,
        });

        on_power_change(&mut w, BlockPos::new(8, 5, 8), true);
        assert_eq!(1, heard);

        on_power_change(&mut w, BlockPos::new(8, 5, 8), true);
        assert_eq!(1, heard);

        on_power_change(&mut w, BlockPos::new(8, 5, 8), false);
        on_power_change(&mut w, BlockPos::new(8, 5, 8), true);
        assert_eq!(2, heard);
    }
}
