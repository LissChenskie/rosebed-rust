//! PORT-STUB: minimal stand-in for the `Watched`/`Metadata` halves of
//! `src/net/packet.zig`.

use crate::shims::block::Stack as NetStack;

pub const MAX_METADATA_TEXT: usize = 64;
pub const METADATA_END: u8 = 127;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Text(&'static [u8]),
    Stack(NetStack),
    Coords([i32; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetadataEntry {
    /// The Zig key is a `u5`; Rust keeps it as `u8`.
    pub key: u8,
    pub value: MetadataValue,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub entries: Vec<MetadataEntry>,
}

impl Metadata {
    pub fn find(&self, key: u8) -> Option<MetadataValue> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.value)
    }

    pub fn byte_at(&self, key: u8) -> Option<i8> {
        match self.find(key)? {
            MetadataValue::Byte(raw) => Some(raw),
            _ => None,
        }
    }

    pub fn int_at(&self, key: u8) -> Option<i32> {
        match self.find(key)? {
            MetadataValue::Int(raw) => Some(raw),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Watched {
    pub entries: Vec<MetadataEntry>,
}

impl Watched {
    pub const MAX_WATCHED: usize = 32;

    pub fn add(&mut self, key: u8, value: MetadataValue) {
        assert!(self.entries.len() < Self::MAX_WATCHED);
        self.entries.push(MetadataEntry { key, value });
    }

    pub fn view(&self) -> Metadata {
        Metadata {
            entries: self.entries.clone(),
        }
    }
}
