//! PORT-STUB: stands in for `src/world/map.zig`, of which `World.zig` only
//! touches `MapData`'s id, dirty flag and the NBT pair. The colour buffer,
//! markers, viewers and payload code are not needed by the World port.

#![allow(non_upper_case_globals)]

use rosebed_core::world::nbt::{self, Compound, Tag};

pub const width: i32 = 128;
pub const height: i32 = 128;
pub const area: usize = (width * height) as usize;
pub const default_scale: u8 = 3;
pub const max_scale: u8 = 4;

#[derive(Clone)]
pub struct MapData {
    pub id: i16,
    pub center_x: i32,
    pub center_z: i32,
    pub scale: u8,
    pub colors: Box<[u8; area]>,
    pub dirty: bool,
}

impl MapData {
    pub fn new(id: i16) -> MapData {
        MapData {
            id,
            center_x: 0,
            center_z: 0,
            scale: default_scale,
            colors: Box::new([0; area]),
            dirty: false,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

pub fn write_to_nbt(data: &MapData, compound: &mut Compound) {
    nbt::put_duped(compound, b"dimension", Tag::Byte(0));
    nbt::put_duped(compound, b"scale", Tag::Byte(data.scale as i8));
    nbt::put_duped(compound, b"xCenter", Tag::Int(data.center_x));
    nbt::put_duped(compound, b"zCenter", Tag::Int(data.center_z));
    nbt::put_duped(compound, b"colors", Tag::ByteArray(data.colors.to_vec()));
}

pub fn read_from_nbt(data: &mut MapData, compound: &Compound) {
    if let Some(Tag::Byte(scale)) = compound.get(b"scale".as_slice()) {
        data.scale = *scale as u8;
    }
    if let Some(value) = nbt::int_field(compound, b"xCenter") {
        data.center_x = value;
    }
    if let Some(value) = nbt::int_field(compound, b"zCenter") {
        data.center_z = value;
    }
    if let Some(Tag::ByteArray(colors)) = compound.get(b"colors".as_slice()) {
        let kept = colors.len().min(area);
        data.colors[..kept].copy_from_slice(&colors[..kept]);
    }
}
