//! Port of `src/world/sign.zig`: the sign tile entity.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use crate::tile;

pub const id_key: &[u8] = b"Sign";
pub const line_count: usize = 4;
pub const max_line_length: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sign {
    pub lines: [[u8; max_line_length]; line_count],
    pub lengths: [u8; line_count],
}

impl Default for Sign {
    fn default() -> Self {
        Sign {
            lines: [[0; max_line_length]; line_count],
            lengths: [0; line_count],
        }
    }
}

impl Sign {
    pub fn line(&self, index: usize) -> &[u8] {
        &self.lines[index][0..self.lengths[index] as usize]
    }

    pub fn set_line(&mut self, index: usize, text: &[u8]) {
        let kept = text.len().min(max_line_length);
        self.lines[index][0..kept].copy_from_slice(&text[0..kept]);
        self.lengths[index] = kept as u8;
    }

    pub fn append(&mut self, index: usize, char: u8) {
        if self.lengths[index] as usize >= max_line_length {
            return;
        }
        self.lines[index][self.lengths[index] as usize] = char;
        self.lengths[index] += 1;
    }

    pub fn backspace(&mut self, index: usize) {
        if self.lengths[index] == 0 {
            return;
        }
        self.lengths[index] -= 1;
    }
}

const line_keys: [&[u8]; line_count] = [b"Text1", b"Text2", b"Text3", b"Text4"];

pub fn store(pos: BlockPos, state: &Sign) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);

    for (key, index) in line_keys.iter().zip(0..) {
        nbt::put_duped(&mut compound, key, Tag::String(state.line(index).to_vec()));
    }

    Tag::Compound(compound)
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Sign,
}

pub fn is_sign(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

fn string_field<'a>(compound: &'a Compound, key: &[u8]) -> &'a [u8] {
    match compound.get(key) {
        Some(Tag::String(value)) => value.as_slice(),
        _ => &[],
    }
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_sign(compound) {
        return None;
    }

    let mut state = Sign::default();
    for (key, index) in line_keys.iter().zip(0..) {
        state.set_line(index, string_field(compound, key));
    }

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backspace_gives_a_line_back_one_character_at_a_time_and_stops_when_empty() {
        let mut state = Sign::default();
        state.set_line(1, b"hi");

        state.backspace(1);
        assert_eq!(b"h".as_slice(), state.line(1));
        state.backspace(1);
        assert_eq!(b"".as_slice(), state.line(1));
        state.backspace(1);
        assert_eq!(b"".as_slice(), state.line(1));
    }

    #[test]
    fn a_signs_four_lines_survive_a_trip_through_nbt() {
        let mut state = Sign::default();
        state.set_line(0, b"Welcome");
        state.set_line(1, b"");
        state.set_line(2, b"to the mine");
        state.set_line(3, b"mind the lava");

        let tag = store(BlockPos::new(4, 63, -7), &state);

        let Tag::Compound(compound) = &tag else {
            panic!("expected a compound tag");
        };
        let restored = load(compound).unwrap();
        assert_eq!(BlockPos::new(4, 63, -7), restored.pos);
        assert_eq!(b"Welcome".as_slice(), restored.state.line(0));
        assert_eq!(b"".as_slice(), restored.state.line(1));
        assert_eq!(b"to the mine".as_slice(), restored.state.line(2));
        assert_eq!(b"mind the lava".as_slice(), restored.state.line(3));
    }
}
