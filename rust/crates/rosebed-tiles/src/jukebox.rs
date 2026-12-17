//! Port of `src/world/jukebox.zig`: the jukebox tile entity.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use rosebed_item::item::Item;
use crate::shims::world::{AuxSfx, World};
use crate::tile;

pub const id_key: &[u8] = b"RecordPlayer";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jukebox {
    pub record: Option<Item>,
}

pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
    world_map.add_jukebox(pos).record = Some(record);
    world_map.set_block_metadata_with_notify(pos, 1);
    world_map.play_aux_sfx(AuxSfx::RecordPlay, pos, record.raw() as i32);
}

pub fn take_record(world_map: &mut World, pos: BlockPos) -> Option<Item> {
    let state = world_map.jukebox_at(pos)?;
    let record = state.record?;
    state.record = None;
    world_map.set_block_metadata_with_notify(pos, 0);
    world_map.play_aux_sfx(AuxSfx::RecordPlay, pos, 0);
    Some(record)
}

pub fn store(pos: BlockPos, state: &Jukebox) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);

    if let Some(record) = state.record {
        nbt::put_duped(&mut compound, b"Record", Tag::Int(record.raw() as i32));
    }

    Tag::Compound(compound)
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Jukebox,
}

pub fn is_jukebox(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_jukebox(compound) {
        return None;
    }

    let raw = nbt::int_field(compound, b"Record").unwrap_or(0);
    let record = if raw > 0 && raw <= u16::MAX as i32 {
        Some(Item::from_raw(raw as u16))
    } else {
        None
    };

    Some(Placed {
        pos: tile::position(compound)?,
        state: Jukebox { record },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::Block;
    use crate::shims::testing;

    #[test]
    fn inserting_a_record_fills_the_jukebox_and_lights_its_metadata() {
        let mut w = testing::flat_world(4);
        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::jukebox);

        assert!(w.jukebox_at(BlockPos::new(8, 4, 8)).is_none());

        insert_record(&mut w, BlockPos::new(8, 4, 8), Item::record_13);
        assert_eq!(1, w.get_block_metadata(BlockPos::new(8, 4, 8)));
        assert_eq!(
            Item::record_13,
            w.jukebox_at(BlockPos::new(8, 4, 8)).unwrap().record.unwrap()
        );
    }

    #[test]
    fn a_jukebox_that_lost_its_block_spills_its_record_and_its_state() {
        let mut w = testing::flat_world(4);
        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::jukebox);
        insert_record(&mut w, BlockPos::new(8, 4, 8), Item::record_13);

        w.spill_orphan_jukeboxes();
        assert_eq!(0, w.dropped.len());

        w.set_block_with_notify(BlockPos::new(8, 4, 8), Block::air);
        w.spill_orphan_jukeboxes();
        assert_eq!(1, w.dropped.len());
        assert_eq!(Item::record_13, w.dropped[0].stack.id.item());
        assert!(w.jukebox_at(BlockPos::new(8, 4, 8)).is_none());
    }

    #[test]
    fn an_empty_jukebox_writes_no_record_tag_and_reads_back_empty() {
        let tag = store(BlockPos::new(3, 70, -9), &Jukebox::default());

        let Tag::Compound(compound) = &tag else {
            panic!("expected a compound tag");
        };
        assert!(compound.get(b"Record".as_slice()).is_none());

        let loaded = load(compound).unwrap();
        assert_eq!(BlockPos::new(3, 70, -9), loaded.pos);
        assert!(loaded.state.record.is_none());
    }

    #[test]
    fn a_tile_entity_of_another_kind_is_not_read_as_a_jukebox() {
        let mut tag = store(BlockPos::new(1, 2, 3), &Jukebox::default());

        let Tag::Compound(compound) = &mut tag else {
            panic!("expected a compound tag");
        };
        let Some(Tag::String(stored)) = compound.get_mut(b"id".as_slice()) else {
            panic!("expected an id string");
        };
        *stored = b"Chest".to_vec();

        assert!(!is_jukebox(compound));
        assert!(load(compound).is_none());
    }

    #[derive(Default)]
    struct AuxSfxLog {
        last: Option<AuxSfx>,
        data: i32,
        count: usize,
    }

    impl AuxSfxLog {
        fn record(context: *mut (), effect: AuxSfx, _: BlockPos, data: i32) {
            let self_: &mut AuxSfxLog = unsafe { &mut *(context as *mut AuxSfxLog) };
            self_.last = Some(effect);
            self_.data = data;
            self_.count += 1;
        }

        fn sink(&mut self) -> crate::shims::world::AuxSfxSink {
            crate::shims::world::AuxSfxSink {
                context: self as *mut AuxSfxLog as *mut (),
                play: AuxSfxLog::record,
            }
        }
    }

    #[test]
    fn a_jukebox_names_the_record_it_starts_and_names_nothing_when_it_stops() {
        let mut w = testing::flat_world(5);

        let mut heard = AuxSfxLog::default();
        w.aux_sfx_sink = Some(heard.sink());
        w.set_block(BlockPos::new(8, 4, 8), Block::jukebox);

        insert_record(&mut w, BlockPos::new(8, 4, 8), Item::record_cat);
        assert_eq!(Some(AuxSfx::RecordPlay), heard.last);
        assert_eq!(Item::record_cat.raw() as i32, heard.data);

        assert_eq!(
            Item::record_cat,
            take_record(&mut w, BlockPos::new(8, 4, 8)).unwrap()
        );
        assert_eq!(Some(AuxSfx::RecordPlay), heard.last);
        assert_eq!(0, heard.data);
        assert_eq!(2, heard.count);
    }
}
