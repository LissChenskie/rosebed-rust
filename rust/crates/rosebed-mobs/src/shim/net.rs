//! PORT-STUB: minimal stand-in for `src/net/packet.zig`'s `Metadata` and
//! `Watched` payloads.

use crate::shim::world::Stack;

pub const MAX_WATCHED: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Text(String),
    Stack(Stack),
    Coords([i32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetadataEntry {
    /// Zig stores a `u5`; Rust has no 5-bit integer, so it is widened to `u8`.
    pub key: u8,
    pub value: MetadataValue,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Metadata<'a> {
    pub entries: &'a [MetadataEntry],
}

impl<'a> Metadata<'a> {
    pub fn find(&self, key: u8) -> Option<&'a MetadataValue> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| &entry.value)
    }

    pub fn byte_at(&self, key: u8) -> Option<i8> {
        match self.find(key)? {
            MetadataValue::Byte(raw) => Some(*raw),
            _ => None,
        }
    }

    pub fn int_at(&self, key: u8) -> Option<i32> {
        match self.find(key)? {
            MetadataValue::Int(raw) => Some(*raw),
            _ => None,
        }
    }

    pub fn text_at(&self, key: u8) -> Option<&'a str> {
        match self.find(key)? {
            MetadataValue::Text(raw) => Some(raw),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Watched {
    entries: Vec<MetadataEntry>,
}

impl Watched {
    pub fn add(&mut self, key: u8, value: MetadataValue) {
        assert!(self.entries.len() < MAX_WATCHED);
        self.entries.push(MetadataEntry { key, value });
    }

    pub fn view(&self) -> Metadata<'_> {
        Metadata {
            entries: &self.entries,
        }
    }
}
